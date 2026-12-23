//! What the registry generates for `@typeslides/components`: the declarations of every
//! component by entry point, the component names the JSX runtime exports and accepts,
//! the catalog and the child rules, all from the component metadata.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use typecore_ooxml::{FieldKind, TokenBinding, TypeBinding, UnionBinding, UnionMember};

use typecore_units::authored::EMU_PER_UNIT;

use crate::Registry;
use crate::convenience::CONVENIENCE;
use typecore_registry::layout::{CONTAINER_PROPS, ITEM_PROPS, ts_type};
use typecore_registry::write::{Target, prop_names};

mod catalog;
mod deck_types;
mod entries;
mod fields;
mod guide;
mod library;
mod model_rules;
mod narrowed;
mod prelude;
mod structured;
mod ts;

pub use catalog::CARD_CHARS;
pub use deck_types::deck_types;
pub use fields::Field;
pub use library::{DrawnDesign, generated_library, library_catalog};
pub(crate) use prelude::declared_values;
use prelude::*;
use ts::{SCHEMA, children_kinds, children_type, qualify};

/// The TypeScript type of a field's value type, before the unit mode is applied.
fn ts_value(value: &str, module: &str, tokens: &BTreeMap<&str, Vec<&TokenBinding>>) -> String {
    match value {
        "bool" | "units::OnOff" => "boolean".into(),
        "String" => "string".into(),
        "i64" | "u64" | "units::XsdDouble" => "number".into(),
        "units::Emu" => "Length".into(),
        "units::Measure" => "Measure".into(),
        "units::AdjCoordinate" => "AdjCoordinate".into(),
        "units::Percent" => "Percent".into(),
        "units::WholePercent" => "WholePercent".into(),
        "units::Angle" => "Angle".into(),
        "units::FontSize" => "FontSize".into(),
        "units::TextPoint" => "TextPoint".into(),
        "units::Twips" => "number".into(),
        "units::AnimateValueTime" => "AnimateValueTime".into(),
        other => match simple_binding(other, module, tokens) {
            Some(Simple::Tokens(t)) => t
                .tokens
                .iter()
                .map(|tok| format!("{tok:?}"))
                .collect::<Vec<_>>()
                .join(" | "),
            Some(Simple::Union(u)) => union_ts(&u),
            None => "string".into(),
        },
    }
}

/// The simple type a value type names when it is no built-in: a token enum, or a union.
enum Simple<'t> {
    Tokens(&'t TokenBinding),
    Union(UnionBinding),
}

impl Simple<'_> {
    /// The simple type's qualified name.
    fn st(&self) -> &'static str {
        match self {
            Simple::Tokens(t) => t.st,
            Simple::Union(u) => u.st,
        }
    }

    /// How many tokens the simple type lists: a token enum's, or those of a union's token
    /// members.
    fn token_count(&self) -> usize {
        match self {
            Simple::Tokens(t) => t.tokens.len(),
            Simple::Union(u) => u
                .members
                .iter()
                .map(|m| match m {
                    UnionMember::Token(t) => t.tokens.len(),
                    UnionMember::Value(_) => 0,
                })
                .sum(),
        }
    }
}

/// The simple type of a field's value type (`module::Name`, or `Name` in `module`): the
/// binding of that module when several modules bind the name, else the first. A list
/// union, and a name that is neither, has none.
fn simple_binding<'t>(
    value: &str,
    module: &str,
    tokens: &BTreeMap<&str, Vec<&'t TokenBinding>>,
) -> Option<Simple<'t>> {
    let (module, name) = match value.rsplit_once("::") {
        Some((m, n)) => (m, n),
        None => (module, value),
    };
    let candidates = tokens.get(name).map(Vec::as_slice).unwrap_or_default();
    if let Some(t) = candidates
        .iter()
        .find(|t| t.st.split(':').next() == Some(module))
        .or_else(|| candidates.first())
    {
        return Some(Simple::Tokens(t));
    }
    let unions = typeslides_model::schema::union_bindings();
    let candidates: Vec<_> = unions.iter().filter(|u| u.rust == name).collect();
    candidates
        .iter()
        .find(|u| u.st.split(':').next() == Some(module))
        .or_else(|| candidates.first())
        .filter(|u| !u.list)
        .map(|u| Simple::Union(**u))
}

/// The TypeScript type of a union value type: its members' tokens and the lexical forms
/// of its other members (a number as a number or its text).
fn union_ts(u: &UnionBinding) -> String {
    let mut parts: Vec<String> = Vec::new();
    for m in u.members {
        match m {
            UnionMember::Token(t) => parts.extend(t.tokens.iter().map(|tok| format!("{tok:?}"))),
            UnionMember::Value("i64" | "u64" | "units::XsdDouble" | "units::Measure") => {
                parts.push("number".into());
                parts.push("`${number}`".into());
            }
            UnionMember::Value("units::XsdBoolean") => {
                parts.push("\"true\" | \"false\"".into());
            }
            UnionMember::Value(_) => parts.push("(string & {})".into()),
        }
    }
    let mut seen = BTreeSet::new();
    parts.retain(|p| seen.insert(p.clone()));
    parts.join(" | ")
}

/// The tokens of a simple type, as a union of string literals.
fn token_union(token_bindings: &[TokenBinding], st: &str) -> String {
    token_bindings
        .iter()
        .find(|t| t.st == st)
        .map(|t| {
            t.tokens
                .iter()
                .map(|tok| format!("{tok:?}"))
                .collect::<Vec<_>>()
                .join(" | ")
        })
        .unwrap_or_else(|| "string".into())
}

impl Registry {
    /// Whether an element of this type can be written with nothing given: it requires no
    /// attribute the registry does not fill, and no choice.
    fn fillable(&self, ct: &str, seen: &mut BTreeSet<String>) -> bool {
        if !seen.insert(ct.to_string()) {
            return true;
        }
        let Some(t) = self.type_of(ct) else {
            return false;
        };
        t.fields.iter().all(|f| match f.kind {
            FieldKind::Attribute => !f.required || ct == "a:CT_NonVisualDrawingProps",
            FieldKind::Choice => !f.required,
            FieldKind::Child => {
                !f.required || f.element.is_some_and(|e| self.fillable(e().ct, seen))
            }
            FieldKind::Text => true,
        })
    }

    /// The props interface of a complex type's component, generic over the unit mode.
    fn props_interface(
        &self,
        t: &TypeBinding,
        tokens: &BTreeMap<&str, Vec<&TokenBinding>>,
    ) -> String {
        let mut out = format!(
            "/** `{}` */\nexport interface {}Props<U extends UnitMode = \"authored\"> {{\n",
            t.ct,
            self.component_name(t.ct)
        );
        for f in self.fields_in(t, tokens, SCHEMA) {
            let _ = writeln!(
                out,
                "  /** {} */\n  {}{}: {};",
                f.doc,
                f.name,
                if f.optional { "?" } else { "" },
                f.ts
            );
        }
        let (text, elements) = children_kinds(self, &self.component_name(t.ct));
        let _ = writeln!(
            out,
            "  children?: {};",
            children_type(text, elements, &self.product().element_types, SCHEMA)
        );
        out.push_str("}\n");
        out
    }

    /// `schema.d.ts`: the shared types, the preset and enumerated values, and every
    /// component's props interface, each generic over the unit mode.
    pub fn schema_typescript(&self) -> String {
        let token_bindings = typeslides_model::schema::token_bindings();
        let mut tokens: BTreeMap<&str, Vec<&TokenBinding>> = BTreeMap::new();
        for t in &token_bindings {
            tokens.entry(t.rust).or_default().push(t);
        }
        let mut out = String::from(HEADER_JS);
        out.push_str(&prelude(&self.product().element_types));
        out.push_str(&length_type());
        let _ = writeln!(
            out,
            "/** A scheme color: the ones the deck's theme defines once `typeslides types` has written them. */\nexport type SchemeColor = [keyof DeckColors] extends [never] ? {} : Extract<keyof DeckColors, string>;",
            token_union(&token_bindings, "a:ST_SchemeColorVal")
        );
        for (alias, st) in [
            ("TextUnderlineType", "a:ST_TextUnderlineType"),
            ("TextStrikeType", "a:ST_TextStrikeType"),
            ("PresetLineDash", "a:ST_PresetLineDashVal"),
            ("PresetPattern", "a:ST_PresetPatternVal"),
            ("PlaceholderType", "p:ST_PlaceholderType"),
        ] {
            let _ = writeln!(
                out,
                "export type {alias} = {};",
                token_union(&token_bindings, st)
            );
        }
        out.push_str(&geometry_type());
        let _ = writeln!(
            out,
            "export type PlaceholderSpec<U extends UnitMode = \"authored\"> = {};",
            ts::props_ref(self, "p:CT_Placeholder", SCHEMA)
        );
        out.push_str(&layout_props());
        for t in self.types() {
            out.push('\n');
            out.push_str(&self.props_interface(t, &tokens));
        }
        out
    }
}

impl Registry {
    /// The detail card of the component `name`, as `catalog/cards.json` holds it; `None`
    /// where no component has the name.
    pub fn card(&self, name: &str) -> Option<serde_json::Value> {
        catalog::card_of(self, name)
    }
}

/// Every generated file of `packages/components`, by its path there.
pub fn generated(registry: &Registry) -> Vec<(String, String)> {
    let mut out = vec![("src/schema.d.ts".to_string(), registry.schema_typescript())];
    out.extend(entries::files(registry));
    out.extend(catalog::files(registry));
    out.push(("catalog/guide.md".to_string(), guide::guide(registry)));
    out.push((
        "catalog/slide.schema.json".to_string(),
        structured::slide_schema(registry),
    ));
    out
}

/// Every generated file of `typeslides-model`, by its path in that crate: the model
/// validation rules the component definitions decide.
pub fn generated_model(registry: &Registry) -> Vec<(String, String)> {
    vec![(
        "src/references/generated.rs".to_string(),
        model_rules::shape_references(registry),
    )]
}

/// The types that are shape-tree elements, which take item props.
pub(crate) const LAID_OUT: &[&str] = &[
    "p:CT_Shape",
    "p:CT_Picture",
    "p:CT_GraphicalObjectFrame",
    "p:CT_Connector",
    "p:CT_GroupShape",
];

/// The layout prop interfaces, from the registry's prop lists.
fn layout_props() -> String {
    let mut out = String::from(
        "/** A layout length: a length with a unit or a percent; EMU as a number in file units. */\nexport type LayoutLength<U extends UnitMode = \"authored\"> = Length<U> | `${number}%`;\n/** What a layout container takes: taffy's container style, in CSS syntax. */\nexport interface LayoutContainerProps<U extends UnitMode = \"authored\"> {\n",
    );
    for name in CONTAINER_PROPS {
        let _ = writeln!(out, "  {name}?: {};", qualify(ts_type(name), SCHEMA));
    }
    out.push_str("}\n/** What an element inside a layout container takes: taffy's item style, in CSS syntax. */\nexport interface LayoutItemProps<U extends UnitMode = \"authored\"> {\n");
    for name in ITEM_PROPS {
        let _ = writeln!(out, "  {name}?: {};", qualify(ts_type(name), SCHEMA));
    }
    out.push_str("}\n");
    out
}

/// The `Length` type: a number with one of the authored length units, and in file units
/// EMU as a number.
fn length_type() -> String {
    let units: Vec<String> = EMU_PER_UNIT
        .iter()
        .map(|(u, _)| format!("\"{u}\""))
        .collect();
    format!(
        "/** A length unit. */\nexport type LengthUnit = {};\n/** A length: a number with a unit, or in file units EMU as a number. */\nexport type Length<U extends UnitMode = \"authored\"> = U extends \"file\" ? number | `${{number}}${{LengthUnit}}` : `${{number}}${{LengthUnit}}`;\n",
        units.join(" | ")
    )
}

/// `PresetGeometry` and `Geometry`: one line per preset, each with the adjust values the
/// preset takes, from the model's preset definitions.
fn geometry_type() -> String {
    let presets: Vec<&str> = typecore_model::geometry::preset_names().collect();
    let mut out = String::from("/** A preset geometry's name. */\nexport type PresetGeometry =\n");
    for p in &presets {
        let _ = writeln!(out, "  | {p:?}");
    }
    out.push_str(";\n/** A preset geometry, by name, or with its adjust values; one `adjust` leaves out takes the preset's default. */\nexport type Geometry =\n");
    for p in &presets {
        let adjusts: Vec<String> = typecore_model::geometry::preset(p)
            .map(|d| {
                d.adjusts()
                    .map(|(n, _)| format!("{n}?: number | string"))
                    .collect()
            })
            .unwrap_or_default();
        let adjust = if adjusts.is_empty() {
            "Record<string, never>".to_string()
        } else {
            format!("{{ {} }}", adjusts.join("; "))
        };
        let _ = writeln!(out, "  | {p:?} | {{ preset: {p:?}; adjust?: {adjust} }}");
    }
    out.push_str(";\n");
    out
}

#[cfg(test)]
mod tests;
