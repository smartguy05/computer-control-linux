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
        todo!("settings: Value::to_toml")
    }

    /// A TOML value as the form holds it; `None` for tables, dates and lists
    /// of anything but text.
    pub fn from_toml(value: &toml::Value) -> Option<Value> {
        let _ = value;
        todo!("settings: Value::from_toml")
    }
}
