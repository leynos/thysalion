//! Stable names shared by the schema, command-line tool and consumers.

use super::super::document::DocumentVersion;

/// Name the immutable publication slot for a document version.
/// For example, `schema_file_name(SUPPORTED_VERSION)` gives
/// `scene-document-1.0.schema.json`.
#[must_use]
pub fn schema_file_name(version: DocumentVersion) -> String {
    format!("scene-document-{version}.schema.json")
}

/// Identify a schema independently of its local directory.
/// For example, `schema_id(SUPPORTED_VERSION)` gives
/// `https://thysalion.df12.net/schemas/scene-document-1.0.schema.json`.
#[must_use]
pub fn schema_id(version: DocumentVersion) -> String {
    format!(
        "https://thysalion.df12.net/schemas/{}",
        schema_file_name(version)
    )
}

/// Label this document version in editor schema pickers.
/// For example, `schema_title(SUPPORTED_VERSION)` gives
/// `Thysalion scene document 1.0`.
#[must_use]
pub fn schema_title(version: DocumentVersion) -> String {
    format!("Thysalion scene document {version}")
}
