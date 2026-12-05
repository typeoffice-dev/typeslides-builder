//! The props of a complex type's component, one record per prop: what its props interface
//! declares and what signature help shows inside a props object literal.

use std::collections::{BTreeMap, BTreeSet};

use typecore_ooxml::{FieldKind, TokenBinding, TypeBinding};

use super::narrowed;
use super::ts::{Ctx, props_ref, qualify, render};
use super::ts_value;
use crate::Registry;
use crate::convenience::CONVENIENCE;
use crate::meta::{PropSource, TsType};
use typecore_registry::write::{Target, prop_names};

/// Types named as an author writes them: no namespace prefix, in authored units.
const PLAIN: Ctx = Ctx {
    prefix: "",
    mode: "",
};

/// One prop of a component as its props interface declares it, `children` aside.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    pub name: String,
    /// Its TypeScript type (`Length`, `"rnd" | "sq" | "flat"`).
    pub ts: String,
    pub optional: bool,
    /// What it writes: the schema row (`` `a:CT_LineProperties@w` ``), or a convenience's
    /// sentence.
    pub doc: String,
    /// The complex type of the element it writes, where it writes one whose props an
    /// object literal gives.
    pub ct: Option<&'static str>,
}

impl Registry {
    /// The props of `t`'s component in the order its props interface declares them, the
    /// types named as `ctx` names them.
    pub(super) fn fields_in(
        &self,
        t: &TypeBinding,
        tokens: &BTreeMap<&str, Vec<&TokenBinding>>,
        ctx: Ctx,
    ) -> Vec<Field> {
        let module = t.ct.split(':').next().unwrap_or_default();
        let props_of = |ct: &str| props_ref(self, ct, ctx);
        let value = |v: &str| qualify(&ts_value(v, module, tokens), ctx);
        let mut out = Vec::new();
        let names = prop_names(t);
        for (name, target) in names.iter() {
            match *target {
                Target::Field(i) if t.fields[i].kind == FieldKind::Choice => {
                    // A repeated choice by its field name: its variants in order.
                    let Some(choice) = t.fields[i].choice else {
                        continue;
                    };
                    let entries: Vec<String> = choice()
                        .variants
                        .iter()
                        .enumerate()
                        .filter_map(|(j, v)| {
                            let variant = names.iter().find_map(|(n, target)| {
                                (*target == Target::Variant(i, j)).then_some(n)
                            })?;
                            let ty = match v.element(crate::EXTENSIONS) {
                                Some(e) => format!("{} | true", props_of(e().ct)),
                                None => value(v.value),
                            };
                            Some(format!("{{ {variant}: {ty} }}"))
                        })
                        .collect();
                    out.push(Field {
                        name: name.clone(),
                        ts: format!("({})[]", entries.join(" | ")),
                        optional: true,
                        doc: "The variants in order, for a list whose variants are mixed.".into(),
                        ct: None,
                    });
                }
                Target::Field(i) => {
                    let f = &t.fields[i];
                    let (ty, optional) = match f.kind {
                        FieldKind::Attribute => {
                            // A shape reference also takes the key of a shape of the part.
                            let ty = value(f.value);
                            let ty = if self.is_shape_reference(t.ct, f.xml) && ty != "string" {
                                format!("{ty} | string")
                            } else {
                                ty
                            };
                            let ty = match narrowed::find(t.ct, f.xml) {
                                Some(n) if ctx.mode.is_empty() => n.union(),
                                Some(n) => n.generic(&ty),
                                None => ty,
                            };
                            (ty, !f.required || t.ct == "a:CT_NonVisualDrawingProps")
                        }
                        _ => {
                            let ty = match f.element {
                                Some(e) => format!("{} | true", props_of(e().ct)),
                                None => value(f.value),
                            };
                            let ty = if f.many {
                                format!("{ty} | ({ty})[]")
                            } else {
                                ty
                            };
                            // Text written as children fills a text slot.
                            // So does a child the element gathers into this field.
                            let optional = !f.required
                                || f.many
                                || self.is_text_slot(t.ct, f.xml)
                                || f.element.is_some_and(|e| {
                                    self.fillable(e().ct, &mut BTreeSet::new())
                                        || self.wraps_into(t.ct, e().ct)
                                });
                            (ty, optional)
                        }
                    };
                    let row = if f.kind == FieldKind::Attribute {
                        format!("{}@{}", t.ct, f.xml)
                    } else {
                        format!("{}/{}", t.ct, f.xml)
                    };
                    out.push(Field {
                        name: name.clone(),
                        ts: ty,
                        optional,
                        doc: format!("`{row}`"),
                        ct: f.element.map(|e| e().ct),
                    });
                }
                Target::Variant(i, j) => {
                    let f = &t.fields[i];
                    let Some(choice) = f.choice else { continue };
                    let v = choice().variants[j];
                    let ty = match v.element(crate::EXTENSIONS) {
                        Some(e) => format!("{} | true", props_of(e().ct)),
                        None => value(v.value),
                    };
                    let ty = if f.many {
                        format!("{ty} | ({ty})[]")
                    } else {
                        ty
                    };
                    out.push(Field {
                        name: name.clone(),
                        ts: ty,
                        optional: true,
                        doc: format!("`{}/{}`", t.ct, v.xml),
                        ct: v.element(crate::EXTENSIONS).map(|e| e().ct),
                    });
                }
            }
        }
        for (_, prop, ts, writes) in CONVENIENCE.iter().filter(|(c, ..)| *c == t.ct) {
            out.push(Field {
                name: (*prop).to_string(),
                ts: qualify(ts, ctx),
                optional: true,
                doc: format!("Writes {writes}."),
                ct: None,
            });
        }
        out
    }

    /// The props of complex type `ct`'s component, as an author names their types.
    pub fn fields_of(&self, ct: &str) -> Option<Vec<Field>> {
        let t = self.type_of(ct)?;
        let token_bindings = typeslides_model::schema::token_bindings();
        let mut tokens: BTreeMap<&str, Vec<&TokenBinding>> = BTreeMap::new();
        for b in &token_bindings {
            tokens.entry(b.rust).or_default().push(b);
        }
        Some(self.fields_in(&t, &tokens, PLAIN))
    }

    /// The props of the object literal reached from complex type `ct`'s props by `path`,
    /// each step a prop that writes an element (`["ln", "solidFill"]`).
    pub fn fields_at(&self, ct: &str, path: &[&str]) -> Option<Vec<Field>> {
        let Some((first, rest)) = path.split_first() else {
            return self.fields_of(ct);
        };
        let next = self
            .fields_of(ct)?
            .into_iter()
            .find(|f| f.name == *first)?
            .ct?;
        self.fields_at(next, rest)
    }

    /// The props of the object literal a component's prop is written as, reached by `path`:
    /// its first step the prop, the others the keys inside it (`["spPr", "ln"]`). None
    /// where the value is not an object of a complex type's props or of a declared object.
    pub fn prop_fields(&self, component: &str, path: &[&str]) -> Option<Vec<Field>> {
        let meta = self.meta(component)?;
        let (first, rest) = path.split_first()?;
        match meta.props {
            PropSource::Schema(ct) => self.fields_at(ct, path),
            PropSource::Declared(declared) => {
                let prop = declared.iter().find(|p| p.name == *first)?;
                self.ts_fields(&prop.ts, rest)
            }
            PropSource::DeclaredOver { over, declared, .. } => {
                match declared.iter().find(|p| p.name == *first) {
                    Some(prop) => self.ts_fields(&prop.ts, rest),
                    None => self.fields_at(over, path),
                }
            }
        }
    }

    /// The props of the object literal a value of `ts` is written as, reached by `path`.
    fn ts_fields(&self, ts: &TsType, path: &[&str]) -> Option<Vec<Field>> {
        match ts {
            TsType::Props(ct) | TsType::Residue(ct) => self.fields_at(ct, path),
            TsType::PropsOmit(ct, omit) => {
                let fields = self.fields_at(ct, path)?;
                if !path.is_empty() {
                    return Some(fields);
                }
                Some(
                    fields
                        .into_iter()
                        .filter(|f| !omit.contains(&f.name.as_str()))
                        .collect(),
                )
            }
            TsType::PropOf(ct, key) => {
                let mut full = vec![*key];
                full.extend_from_slice(path);
                self.fields_at(ct, &full)
            }
            TsType::Object(fields) => match path.split_first() {
                None => Some(
                    fields
                        .iter()
                        .map(|f| Field {
                            name: f.name.to_string(),
                            ts: render(self, &f.ty, PLAIN),
                            optional: f.optional,
                            doc: String::new(),
                            ct: None,
                        })
                        .collect(),
                ),
                Some((first, rest)) => {
                    let f = fields.iter().find(|f| f.name == *first)?;
                    self.ts_fields(&f.ty, rest)
                }
            },
            TsType::Array(inner) => self.ts_fields(inner, path),
            TsType::Union(members) => members.iter().find_map(|m| self.ts_fields(m, path)),
            TsType::Name(_) | TsType::Literals(_) => None,
        }
    }
}
