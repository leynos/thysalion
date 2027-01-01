//! Test-side contract shared by the differential and fixture checks.

use std::io;

use cap_std::{ambient_authority, fs_utf8::Dir};
use serde_json::Value;
use thysalion_world::scene::{document::SUPPORTED_VERSION, schema::schema_file_name};

/// Loader code, representative schema location and constraint keyword.
pub const LOCAL_RULES: [(&str, &str, &str); 8] = [
    (
        "scene.version.unsupported",
        "/properties/version/properties/major",
        "const",
    ),
    (
        "scene.chunk-size.not-design",
        "/properties/chunk_size",
        "maximum",
    ),
    (
        "scene.dimensions.zero",
        "/$defs/ExtentDocument/properties/x",
        "minimum",
    ),
    (
        "scene.dimensions.unaligned",
        "/$defs/ExtentDocument/properties/x",
        "multipleOf",
    ),
    ("scene.palette.empty", "/properties/palette", "minItems"),
    ("scene.palette.too-large", "/properties/palette", "maxItems"),
    (
        "scene.palette.emission-out-of-range",
        "/$defs/EmissionDocument/properties/intensity",
        "maximum",
    ),
    (
        "scene.voxels.zero-length-run",
        "/$defs/VoxelRunDocument/properties/length",
        "minimum",
    ),
];

/// Decoder failures lack a diagnostic code.
pub fn structural(code: Option<&str>) -> bool {
    code.is_none_or(|key| LOCAL_RULES.iter().any(|row| row.0 == key))
}

/// Compile the published file once per sweep.
pub fn validator() -> io::Result<jsonschema::Validator> {
    let dir = Dir::open_ambient_dir("../../schemas", ambient_authority())?;
    let bytes = dir.read(schema_file_name(SUPPORTED_VERSION))?;
    jsonschema::validator_for(&serde_json::from_slice(&bytes)?)
        .map_err(|error| io::Error::other(error.to_string()))
}

/// Visit compound nodes as well as leaves so tag and key edits remain isolated.
pub fn sites<'a>(node: &'a Value, path: &str, out: &mut Vec<(String, &'a Value)>) {
    out.push((path.to_owned(), node));
    match node {
        Value::Array(values) => {
            for (i, item) in values.iter().enumerate() {
                sites(item, &format!("{path}/{i}"), out);
            }
        }
        Value::Object(map) => {
            for (key, item) in map {
                sites(item, &format!("{path}/{key}"), out);
            }
        }
        _ => {}
    }
}
