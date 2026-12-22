//! An entry's value checked against its kind, with a plain sentence naming
//! the setting when it does not fit.

use super::{Entry, Kind, Unit};
use crate::settings::Value;

pub(super) fn check(entry: &Entry, value: &Value) -> Result<(), String> {
    let label = entry.label;
    match (entry.kind, value) {
        (Kind::Switch, Value::Bool(_)) => Ok(()),
        (Kind::Switch, _) => Err(format!("{label} is either on or off.")),
        (Kind::Choice(choices), v) => {
            if choices.iter().any(|c| c.value.value() == *v) {
                Ok(())
            } else {
                let names: Vec<&str> = choices.iter().map(|c| c.label).collect();
                Err(format!(
                    "{label} must be one of its options: {}.",
                    names.join("; ")
                ))
            }
        }
        (Kind::Whole { min, max, .. }, Value::Whole(n)) if (min..=max).contains(n) => Ok(()),
        (Kind::Whole { min, max, unit, .. }, _) => Err(format!(
            "{label} must be a whole number from {min} to {max}{}.",
            unit_words(unit)
        )),
        (Kind::Decimal { min, max, unit, .. }, v) => match decimal(v) {
            Some(n) if n >= min && n <= max => Ok(()),
            _ => Err(format!(
                "{label} must be a number from {min} to {max}{}.",
                unit_words(unit)
            )),
        },
        (Kind::List, Value::List(_)) => Ok(()),
        (Kind::List, _) => Err(format!("{label} is a list, one item per line.")),
        (Kind::Text | Kind::Chord | Kind::Device(_) | Kind::Path, Value::Text(t)) => {
            if t.contains('\n') {
                Err(format!("{label} must be on one line."))
            } else {
                Ok(())
            }
        }
        (Kind::Text | Kind::Chord | Kind::Device(_) | Kind::Path, _) => {
            Err(format!("{label} must be text."))
        }
    }
}

/// A decimal or whole value as a number.
pub(crate) fn decimal(value: &Value) -> Option<f64> {
    match value {
        Value::Decimal(n) => Some(*n),
        Value::Whole(n) => Some(*n as f64),
        _ => None,
    }
}

fn unit_words(unit: Unit) -> String {
    match unit.label() {
        "" => String::new(),
        words => format!(" {words}"),
    }
}
