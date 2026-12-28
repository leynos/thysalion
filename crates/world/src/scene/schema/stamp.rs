//! Stable names shared by the schema, command-line tool and consumers.

use super::super::document::DocumentVersion;

/// Name the immutable publication slot for a document version.
///
/// ```
/// use thysalion_world::scene::{document::SUPPORTED_VERSION, schema::schema_file_name};
/// assert_eq!(
///     schema_file_name(SUPPORTED_VERSION),
///     "scene-document-1.0.schema.json"
/// );
/// ```
#[must_use]
pub fn schema_file_name(version: DocumentVersion) -> String {
    format!("scene-document-{version}.schema.json")
}

/// Identify a schema independently of its local directory.
///
/// ```
/// use thysalion_world::scene::{document::SUPPORTED_VERSION, schema::schema_id};
/// assert!(schema_id(SUPPORTED_VERSION).starts_with("https://thysalion.df12.net/schemas/"));
/// ```
#[must_use]
pub fn schema_id(version: DocumentVersion) -> String {
    format!(
        "https://thysalion.df12.net/schemas/{}",
        schema_file_name(version)
    )
}

/// Label this document version in editor schema pickers.
///
/// ```
/// use thysalion_world::scene::{document::SUPPORTED_VERSION, schema::schema_title};
/// assert_eq!(
///     schema_title(SUPPORTED_VERSION),
///     "Thysalion scene document 1.0"
/// );
/// ```
#[must_use]
pub fn schema_title(version: DocumentVersion) -> String {
    format!("Thysalion scene document {version}")
}
