//! A setting's value as the form holds it: what the file's TOML value means,
//! without its spelling.

/// One setting's value.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Bool(bool),
    Whole(i64),
    /// Kept as the file writes it (`0.9`, never `0.8999999761581421`).
    Decimal(f64),
    /// Text, a choice's word, a chord, a device name or a path.
    Text(String),
    /// A list of text (hidden apps).
    List(Vec<String>),
}

impl Value {
    /// As a TOML value, to write it.
    pub fn to_toml(&self) -> toml::Value {
        match self {
            Self::Bool(b) => toml::Value::Boolean(*b),
            Self::Whole(n) => toml::Value::Integer(*n),
            Self::Decimal(n) => toml::Value::Float(*n),
            Self::Text(t) => toml::Value::String(t.clone()),
            Self::List(items) => {
                toml::Value::Array(items.iter().cloned().map(toml::Value::String).collect())
            }
        }
    }

    /// As a `toml_edit` value, to write into the file.
    pub(crate) fn to_edit(&self) -> toml_edit::Value {
        match self {
            Self::Bool(b) => (*b).into(),
            Self::Whole(n) => (*n).into(),
            Self::Decimal(n) => (*n).into(),
            Self::Text(t) => t.as_str().into(),
            Self::List(items) => {
                toml_edit::Value::Array(items.iter().map(String::as_str).collect())
            }
        }
    }

    /// What a text box shows for it: a list is one item per line.
    pub fn text(&self) -> String {
        match self {
            Self::Bool(true) => "on".into(),
            Self::Bool(false) => "off".into(),
            Self::Whole(n) => n.to_string(),
            Self::Decimal(n) => n.to_string(),
            Self::Text(t) => t.clone(),
            Self::List(items) => items.join("\n"),
        }
    }

    /// A TOML value as the form holds it; `None` for tables, dates and lists
    /// of anything but text.
    pub fn from_toml(value: &toml::Value) -> Option<Value> {
        Some(match value {
            toml::Value::Boolean(b) => Self::Bool(*b),
            toml::Value::Integer(n) => Self::Whole(*n),
            toml::Value::Float(n) => Self::Decimal(*n),
            toml::Value::String(t) => Self::Text(t.clone()),
            toml::Value::Array(items) => Self::List(
                items
                    .iter()
                    .map(|v| v.as_str().map(str::to_string))
                    .collect::<Option<Vec<_>>>()?,
            ),
            toml::Value::Table(_) | toml::Value::Datetime(_) => return None,
        })
    }
}

impl Value {
    /// The same setting value: decimals compared as the config holds them
    /// (`f32`), a whole number equal to a decimal one, list items trimmed.
    pub(crate) fn same(&self, other: &Value) -> bool {
        use crate::settings::schema::decimal;
        match (self, other) {
            (Self::Decimal(_), _) | (_, Self::Decimal(_)) => {
                match (decimal(self), decimal(other)) {
                    (Some(a), Some(b)) => (a as f32) == (b as f32),
                    _ => false,
                }
            }
            (Self::List(a), Self::List(b)) => {
                a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.trim() == y.trim())
            }
            (a, b) => a == b,
        }
    }

    /// A decimal as the file would write it: `0.9f32` read back as `0.9`.
    pub(crate) fn shortest(self) -> Value {
        match self {
            Self::Decimal(n) => {
                let short = (n as f32).to_string();
                Self::Decimal(short.parse().unwrap_or(n))
            }
            other => other,
        }
    }
}
