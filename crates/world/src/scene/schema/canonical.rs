//! Stable publication bytes even when another crate enables `preserve_order`.

use serde_json::Value;

/// Sort a fresh tree so feature unification cannot affect the committed bytes.
pub(super) fn render_canonical(value: &Value) -> Result<String, serde_json::Error> {
    let mut sorted = value.clone();
    sorted.sort_all_objects();
    let mut text = serde_json::to_string_pretty(&sorted)?;
    text.push('\n');
    Ok(text)
}
