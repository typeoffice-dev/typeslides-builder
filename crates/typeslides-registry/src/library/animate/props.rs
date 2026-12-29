//! Reading the props of an effect's call.

use super::super::{declared, js, record};
use super::nodes::thousandths;
use typecore_registry::node::{Node, Prop};

/// A prop the call `n` states, `null` read as absent.
pub(super) fn given<'n>(n: &'n Node, name: &str) -> Option<&'n Prop> {
    n.props.get(name).filter(|value| **value != Prop::Null)
}

/// Refuses a prop the component of the call `n` does not take.
pub(super) fn only_declared(n: &Node) -> Result<(), String> {
    let Some(taken) = record(&n.component).map(declared) else {
        return Ok(());
    };
    match n.props.keys().find(|name| !taken.contains(&name.as_str())) {
        None => Ok(()),
        Some(name) => Err(format!("{} has no prop {name}", n.component)),
    }
}

/// A percent the prop `name` states with its unit, in thousandths.
pub(super) fn percent(n: &Node, name: &str) -> Result<Option<f64>, String> {
    given(n, name)
        .map(|value| percent_of(value, name))
        .transpose()
}

/// `value`, stated for `name`, as a percent in thousandths.
pub(super) fn percent_of(value: &Prop, name: &str) -> Result<f64, String> {
    let read = match value {
        Prop::String(_) => thousandths(value),
        _ => None,
    };
    read.ok_or_else(|| {
        format!(
            "{name} is a percent such as \"50%\", not {}",
            js::string(value)
        )
    })
}

/// A share in thousandths as a percent with its unit.
pub(super) fn stated_percent(thousandths: f64) -> Prop {
    Prop::String(format!("{}%", js::number(thousandths / 1000.0)))
}

/// A prop of an effect that is true or false, false where it is not written.
pub(super) fn flag(n: &Node, name: &str) -> Result<bool, String> {
    truth(given(n, name), name)
}

/// `value`, stated for `name`, as true or false; false where none is stated.
pub(super) fn truth(value: Option<&Prop>, name: &str) -> Result<bool, String> {
    match value {
        None => Ok(false),
        Some(Prop::Bool(b)) => Ok(*b),
        Some(other) => Err(format!(
            "{name} is true or false, not {}",
            js::string(other)
        )),
    }
}

/// A prop that counts seconds, in whole milliseconds.
pub(super) fn milliseconds(n: &Node, name: &str) -> Result<Option<f64>, String> {
    match given(n, name) {
        None => Ok(None),
        Some(Prop::Number(s)) => Ok(Some(js::round(s * 1000.0))),
        Some(_) => Err(format!("an effect's {name} is a number of seconds")),
    }
}

/// The key of the shape the prop `name` names, `None` where it is not written.
pub(super) fn shape(n: &Node, name: &str) -> Result<Option<String>, String> {
    match given(n, name) {
        None => Ok(None),
        Some(Prop::String(key)) => Ok(Some(key.clone())),
        Some(other) => Err(format!(
            "{name} names a shape by its key, not {}",
            js::string(other)
        )),
    }
}
