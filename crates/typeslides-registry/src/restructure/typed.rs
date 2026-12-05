//! Walks over a component's schema props by the types of the fields they fill: R1's empty
//! required elements and R3's numbers in unit fields.

use std::collections::BTreeMap;

use typecore_ooxml::{FieldKind, TypeBinding};

use super::units::{print_leaves, unit_kind};
use crate::Registry;
use typecore_registry::node::Prop;
use typecore_registry::write::{Target, prop_name, prop_names, variant_prop_name};

type Props = BTreeMap<String, Prop>;

/// What a walk does at each prop.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// R1: take out an empty required element.
    OmitEmpties,
    /// R3: write a bare number of a unit field as its unit string.
    PrintUnits,
}

/// The element type and the value type a prop fills: what its object is written as, and what
/// its bare value is read as.
struct Filled {
    element: Option<TypeBinding>,
    value: &'static str,
    required: bool,
    many: bool,
    /// The field's index, for a many-choice list whose items name their variants.
    field: usize,
}

fn filled(ty: &TypeBinding, name: &str) -> Option<Filled> {
    let target = prop_names(ty)
        .iter()
        .find(|(n, _)| n == name)
        .map(|(_, t)| *t)?;
    Some(match target {
        Target::Field(i) => {
            let f = &ty.fields[i];
            Filled {
                element: f.element.map(|e| e()),
                value: f.value,
                required: f.required && f.kind == FieldKind::Child,
                many: f.many,
                field: i,
            }
        }
        Target::Variant(i, j) => {
            let v = &ty.fields[i].choice?().variants[j];
            // A variant of a many-choice field is a list of that variant when the source
            // holds only that kind (`r: [...]`).
            Filled {
                element: v.element(crate::EXTENSIONS).map(|e| e()),
                value: v.value,
                required: false,
                many: ty.fields[i].many,
                field: i,
            }
        }
    })
}

/// The variant a key of a many-choice list item names (`lumMod` in `{ lumMod: { val } }`).
fn choice_item(ty: &TypeBinding, field: usize, key: &str) -> Option<Filled> {
    let choice = ty.fields[field].choice?();
    let v = choice.variants.iter().find(|v| {
        variant_prop_name(v.variant) == key
            || prop_name(v.xml.rsplit(':').next().unwrap_or(v.xml)) == key
    })?;
    Some(Filled {
        element: v.element(crate::EXTENSIONS).map(|e| e()),
        value: v.value,
        required: false,
        many: false,
        field,
    })
}

impl Registry {
    /// Takes out of `props` (of an element of type `ct`) every empty required element
    /// (`spPr: true`, `bodyPr: true`), at any depth: the writer writes a required element
    /// empty when nothing gives it. Returns how many it took out.
    pub(crate) fn omit_required_empties(&self, ct: &str, props: &mut Props) -> usize {
        self.type_of(ct)
            .map_or(0, |ty| walk(&ty, props, Mode::OmitEmpties))
    }

    /// Writes every bare number of a unit field in `props` (of an element of type `ct`) as
    /// its unit string. Returns how many it wrote.
    pub(crate) fn print_unit_fields(&self, ct: &str, props: &mut Props) -> usize {
        self.type_of(ct)
            .map_or(0, |ty| walk(&ty, props, Mode::PrintUnits))
    }

    /// How many bare numbers stand in unit fields of `props`, the props of a `component`
    /// element (M3 of an element, conveniences left out).
    pub fn bare_unit_numbers(&self, component: &str, props: &Props) -> usize {
        let Some(ct) = self.props_ct(component) else {
            return 0;
        };
        let mut copy = props.clone();
        self.print_unit_fields(ct, &mut copy)
    }
}

impl Registry {
    /// `props` (of an element of type `ct`) in one form of the forms that write the same XML,
    /// at any depth: a nested element's conveniences resolved, a list of one item in a field
    /// that may repeat is the item, and a repeated choice's list whose variants run in the
    /// order the writer writes variant props (by name) is the variants' own props, as a
    /// library expansion writes them (`choice2: [{ catAx }, { valAx }]` is `catAx` and
    /// `valAx`).
    pub(crate) fn canonical_props(&self, ct: &str, props: &mut Props) {
        if let Some(ty) = self.type_of(ct) {
            canonical(&ty, props);
        }
    }
}

/// The variant index of a many-choice list item, by the key that names it.
fn variant_index(ty: &TypeBinding, field: usize, key: &str) -> Option<usize> {
    let choice = ty.fields[field].choice?();
    choice.variants.iter().position(|v| {
        variant_prop_name(v.variant) == key
            || prop_name(v.xml.rsplit(':').next().unwrap_or(v.xml)) == key
    })
}

fn canonical(ty: &TypeBinding, props: &mut Props) {
    let names = prop_names(ty);
    let keys: Vec<String> = props.keys().cloned().collect();
    for key in keys {
        let Some((_, target)) = names.iter().find(|(n, _)| *n == key) else {
            continue;
        };
        let Target::Field(i) = *target else { continue };
        let f = &ty.fields[i];
        if f.kind != FieldKind::Choice || !f.many {
            continue;
        }
        let Some(Prop::List(items)) = props.get(&key) else {
            continue;
        };
        // Each item one variant, the variants in the order the writer writes variant props
        // (by prop name), none already a prop.
        let mut runs: Vec<(usize, String, Vec<Prop>)> = Vec::new();
        let mut ordered = true;
        for item in items {
            let Prop::Object(o) = item else {
                ordered = false;
                break;
            };
            let mut entries = o.iter();
            let (Some((k, v)), None) = (entries.next(), entries.next()) else {
                ordered = false;
                break;
            };
            let Some(j) = variant_index(ty, i, k) else {
                ordered = false;
                break;
            };
            let Some((name, _)) = names.iter().find(|(_, t)| *t == Target::Variant(i, j)) else {
                ordered = false;
                break;
            };
            match runs.last_mut() {
                Some((last, _, values)) if *last == j => values.push(v.clone()),
                Some((_, last, _)) if last.as_str() > name.as_str() => {
                    ordered = false;
                    break;
                }
                _ => runs.push((j, name.clone(), vec![v.clone()])),
            }
        }
        if !ordered || runs.iter().any(|(_, name, _)| props.contains_key(name)) {
            continue;
        }
        props.remove(&key);
        for (_, name, mut values) in runs {
            let value = if values.len() == 1 {
                values.remove(0)
            } else {
                Prop::List(values)
            };
            props.insert(name, value);
        }
    }
    let keys: Vec<String> = props.keys().cloned().collect();
    for key in keys {
        let Some(f) = filled(ty, &key) else { continue };
        let Some(held) = props.get_mut(&key) else {
            continue;
        };
        if f.many
            && let Prop::List(items) = held
            && items.len() == 1
        {
            *held = items.remove(0);
        }
        match (&f.element, held) {
            (Some(e), Prop::Object(o)) => nested(e, o),
            (Some(e), Prop::List(items)) => {
                for item in items {
                    if let Prop::Object(o) = item {
                        nested(e, o);
                    }
                }
            }
            (None, Prop::List(items)) if f.many => {
                for item in items {
                    if let Prop::Object(o) = item {
                        let keys: Vec<String> = o.keys().cloned().collect();
                        for k in keys {
                            if let Some(v) = choice_item(ty, f.field, &k)
                                && let (Some(e), Some(Prop::Object(inner))) =
                                    (&v.element, o.get_mut(&k))
                            {
                                nested(e, inner);
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

/// A nested element's props in canonical form, its own conveniences resolved first (a
/// chart series' `spPr: { fill }`), as the writer resolves them.
fn nested(ty: &TypeBinding, props: &mut Props) {
    if let Ok(expanded) = crate::convenience::expand(ty.ct, props) {
        *props = expanded;
    }
    canonical(ty, props);
}

fn walk(ty: &TypeBinding, props: &mut Props, mode: Mode) -> usize {
    let mut n = 0;
    let names: Vec<String> = props.keys().cloned().collect();
    for name in names {
        let Some(f) = filled(ty, &name) else {
            continue;
        };
        if mode == Mode::OmitEmpties && f.required && props.get(&name) == Some(&Prop::Bool(true)) {
            props.remove(&name);
            n += 1;
            continue;
        }
        n += value(ty, &f, props.get_mut(&name), mode);
    }
    n
}

/// Walks the value a prop holds, by what its field writes.
fn value(ty: &TypeBinding, f: &Filled, held: Option<&mut Prop>, mode: Mode) -> usize {
    let Some(held) = held else {
        return 0;
    };
    if f.element.is_none()
        && mode == Mode::PrintUnits
        && let Some(kind) = unit_kind(f.value)
    {
        return print_leaves(kind, held);
    }
    match (&f.element, held) {
        (Some(e), Prop::Object(o)) => walk(e, o, mode),
        (Some(e), Prop::List(items)) if f.many => items
            .iter_mut()
            .map(|i| match i {
                Prop::Object(o) => walk(e, o, mode),
                _ => 0,
            })
            .sum(),
        // A many-choice field: `choice: [{ lumMod: { val } }, …]`, each item one variant.
        (None, Prop::List(items)) if f.many => items
            .iter_mut()
            .map(|item| {
                let Prop::Object(o) = item else {
                    return 0;
                };
                let keys: Vec<String> = o.keys().cloned().collect();
                keys.iter()
                    .map(|k| match choice_item(ty, f.field, k) {
                        Some(v) => value(ty, &v, o.get_mut(k), mode),
                        None => 0,
                    })
                    .sum::<usize>()
            })
            .sum(),
        _ => 0,
    }
}
