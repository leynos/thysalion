//! Translate schemars' Rust-specific formats into portable inclusive bounds.

use schemars::Schema;
use serde_json::Value;

use super::SchemaError;

/// Reject wider types until the wire contract defines a lossless representation.
fn range(format: &str) -> Option<(i64, i64)> {
    match format {
        "uint8" => Some((0, i64::from(u8::MAX))),
        "uint16" => Some((0, i64::from(u16::MAX))),
        "uint32" => Some((0, i64::from(u32::MAX))),
        "int8" => Some((i64::from(i8::MIN), i64::from(i8::MAX))),
        "int16" => Some((i64::from(i16::MIN), i64::from(i16::MAX))),
        "int32" => Some((i64::from(i32::MIN), i64::from(i32::MAX))),
        _ => None,
    }
}

/// Preserve tighter field rules. Leave unknown integer formats in place until
/// the complete schema is available to report their JSON Pointer.
pub(super) fn constrain(schema: &mut Schema) {
    let Some(format) = schema.get("format").and_then(Value::as_str) else {
        return;
    };
    if schema.get("type").and_then(Value::as_str) == Some("integer") {
        let Some((low, high)) = range(format) else {
            return;
        };
        let minimum = schema.get("minimum").and_then(Value::as_i64).unwrap_or(low);
        let maximum = schema
            .get("maximum")
            .and_then(Value::as_i64)
            .unwrap_or(high);
        schema.insert("minimum".into(), low.max(minimum).into());
        schema.insert("maximum".into(), high.min(maximum).into());
    }
    schema.remove("format");
}

/// Every definition is inline in the root tree, including referenced schemas.
/// Walking the definitions once avoids cycles through references.
pub(super) fn check(value: &Value, pointer: &str) -> Result<(), SchemaError> {
    if let Some(format) = value.get("format").and_then(Value::as_str) {
        return Err(SchemaError::UnsupportedIntegerFormat {
            format: format.into(),
            pointer: pointer.into(),
        });
    }
    match value {
        Value::Object(map) => map.iter().try_for_each(|(name, child)| {
            let key = name.replace('~', "~0").replace('/', "~1");
            check(child, &format!("{pointer}/{key}"))
        }),
        Value::Array(items) => items
            .iter()
            .enumerate()
            .try_for_each(|(index, child)| check(child, &format!("{pointer}/{index}"))),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    //! Unknown widths must identify the offending field before publication.
    use schemars::transform::{RecursiveTransform, Transform as _};

    use super::*;

    #[test]
    fn reports_unknown_integer_at_escaped_pointer() {
        let mut schema = schemars::json_schema!({"oneOf":[{"properties":{
            "x/y~":{"type":"integer","format":"uint64"}
        }}]});
        RecursiveTransform(constrain).transform(&mut schema);
        assert!(
            matches!(check(schema.as_value(), ""),
            Err(SchemaError::UnsupportedIntegerFormat {format,pointer})
            if format=="uint64" && pointer=="/oneOf/0/properties/x~1y~0"),
            "unknown widths must not silently lose their format"
        );
    }
}
