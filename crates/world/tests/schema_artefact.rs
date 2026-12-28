//! Check the published schema's stamp, portability and frozen history.

use std::{collections::BTreeMap, io};

use camino::Utf8Path;
use cap_std::{ambient_authority, fs_utf8::Dir};
use googletest::prelude::{assert_that, eq};
use pretty_assertions::assert_eq;
use rstest::rstest;
use serde_json::{Value, json};
use thysalion_world::scene::{
    document::{DocumentVersion, SUPPORTED_VERSION},
    schema::{
        ArtefactStatus,
        compare_artefact,
        render_scene_document_schema,
        scene_document_schema,
        schema_file_name,
        schema_id,
        schema_title,
    },
};

/// Every earlier file must be present and byte-identical.
const FROZEN_SCHEMAS: &[(&str, &str)] = &[];
/// Draft 2020-12 keywords used by the document model.
const ALLOWED: &str = concat!(
    "$comment $defs $id $ref $schema additionalProperties allOf anyOf const ",
    "default description enum items maxItems maximum minItems minimum multipleOf ",
    "oneOf prefixItems properties required title type"
);

/// Open the repository's published artefacts independent of the test runner's cwd.
fn schema_dir() -> io::Result<Dir> {
    let path = Utf8Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas");
    Dir::open_ambient_dir(path, ambient_authority())
}

/// Read every publication, including unexpected files.
fn schema_files(dir: &Dir) -> io::Result<BTreeMap<String, Vec<u8>>> {
    dir.read_dir(".")?
        .map(|entry| {
            let name = entry?.file_name()?;
            let bytes = dir.read(&name)?;
            Ok((name, bytes))
        })
        .collect()
}

/// Extract the document version from a publication name.
fn filename_version(name: &str) -> Option<DocumentVersion> {
    let version = name
        .strip_prefix("scene-document-")?
        .strip_suffix(".schema.json")?;
    let (major, minor) = version.split_once('.')?;
    Some(DocumentVersion {
        major: major.parse().ok()?,
        minor: minor.parse().ok()?,
    })
}

/// Removing each expected name also detects duplicate and unlisted entries.
fn inventory_matches(mut files: BTreeMap<String, Vec<u8>>, frozen: &[(&str, &str)]) -> bool {
    if files.remove(&schema_file_name(SUPPORTED_VERSION)).is_none() {
        return false;
    }
    for &(name, hash) in frozen {
        let Some(version) = filename_version(name).filter(|v| *v < SUPPORTED_VERSION) else {
            return false;
        };
        let Some(bytes) = files.remove(name) else {
            return false;
        };
        if !serde_json::from_slice(&bytes).is_ok_and(|doc| matches_stamp(doc, version))
            || blake3::hash(&bytes).to_hex().as_str() != hash
        {
            return false;
        }
    }
    files.is_empty()
}

/// Count all keywords and collect the integer ranges actually reached.
#[derive(Default)]
struct Audit {
    /// Number of keyword occurrences.
    keywords: usize,
    /// Inclusive ranges on integer schemas.
    bounds: Vec<(i64, i64)>,
    /// Unexpected keywords or incomplete ranges.
    issues: Vec<String>,
}

/// Look for integer alternatives as well as an integer-only field.
fn integer_type(kind: &Value) -> bool {
    kind == "integer"
        || kind
            .as_array()
            .into_iter()
            .flatten()
            .any(|t| t == "integer")
}

impl Audit {
    /// Traverse definitions once and check that all references resolve locally.
    fn visit(&mut self, root: &Value, node: &Value) {
        for item in node.as_array().into_iter().flatten() {
            self.visit(root, item);
        }
        let Some(map) = node.as_object() else { return };
        if node.get("type").is_some_and(integer_type) {
            self.integer(node);
        }
        for (key, child) in map {
            self.keywords += 1;
            if !ALLOWED
                .split_ascii_whitespace()
                .any(|allowed| allowed == key)
            {
                self.issues.push(key.clone());
            }
            match key.as_str() {
                "properties" | "$defs" => {
                    self.named_children(root, child);
                }
                "$ref" => self.reference(root, child),
                _ => self.visit(root, child),
            }
        }
    }

    /// Property names and definition names are data, not keywords.
    fn named_children(&mut self, root: &Value, map: &Value) {
        for schema in map.as_object().into_iter().flat_map(|m| m.values()) {
            self.visit(root, schema);
        }
    }

    /// The artefact must work without retrieving any other files.
    fn reference(&mut self, root: &Value, child: &Value) {
        let target = child
            .as_str()
            .and_then(|s| s.strip_prefix("#/$defs/"))
            .and_then(|name| root.get("$defs")?.get(name));
        if target.is_none() {
            self.issues.push(format!("bad reference {child}"));
        }
    }

    /// A missing bound would let an out-of-range integer through.
    fn integer(&mut self, node: &Value) {
        let bound = |key: &str| node.get(key).and_then(Value::as_i64);
        match (bound("minimum"), bound("maximum")) {
            (Some(min), Some(max)) => self.bounds.push((min, max)),
            _ => self.issues.push(format!("unbounded {node}")),
        }
    }
}

/// Read the artefact identified by the supported version.
fn current_bytes() -> io::Result<Vec<u8>> {
    schema_dir()?.read(schema_file_name(SUPPORTED_VERSION))
}

#[test]
fn committed_schema_is_current() {
    let bytes = current_bytes().expect("read publication");
    let rendered = render_scene_document_schema().expect("render schema");
    assert_eq!(bytes, rendered.as_bytes());
    let current = compare_artefact(&bytes).expect("compare schema");
    assert_that!(current, eq(ArtefactStatus::Current));
    let mut stale = bytes;
    *stale.first_mut().expect("schema has bytes") ^= 1;
    let status = compare_artefact(&stale).expect("compare stale schema");
    assert_that!(status, eq(ArtefactStatus::Stale));
}

#[rstest]
#[case(0, 0)]
#[case(1, 0)]
#[case(1, 3)]
#[case(2, 0)]
fn stamp_strings_follow_version(#[case] major: u16, #[case] minor: u16) {
    let version = DocumentVersion { major, minor };
    let name = format!("scene-document-{major}.{minor}.schema.json");
    let id = format!("https://thysalion.df12.net/schemas/{name}");
    let title = format!("Thysalion scene document {major}.{minor}");
    assert_that!(schema_file_name(version), eq(&name));
    assert_that!(schema_id(version), eq(&id));
    assert_that!(schema_title(version), eq(&title));
}

#[test]
fn committed_schema_carries_the_stamp() {
    let bytes = current_bytes().expect("read publication");
    let schema: Value = serde_json::from_slice(&bytes).expect("parse committed schema");
    assert!(matches_stamp(schema, SUPPORTED_VERSION));
}

fn matches_stamp(mut schema: Value, version: DocumentVersion) -> bool {
    let Some(stamp) = schema
        .pointer_mut("/properties/version")
        .and_then(Value::as_object_mut)
    else {
        return false;
    };
    stamp.remove("description");
    schema.get("$id") == Some(&json!(schema_id(version)))
        && schema.get("title") == Some(&json!(schema_title(version)))
        && schema.pointer("/properties/version") == Some(version.acceptance_schema().as_value())
}

#[test]
fn integer_bounds_and_portable_keywords_are_complete() {
    let schema = scene_document_schema().expect("build schema");
    let value = schema.as_value();
    let mut audit = Audit::default();
    audit.visit(value, value);
    assert!(audit.issues.is_empty(), "schema audit: {:?}", audit.issues);
    assert!(
        audit.keywords > 50,
        "walked only {} keywords",
        audit.keywords
    );
    for range in [
        (0, 255),
        (0, 65535),
        (0, i64::from(u32::MAX)),
        (i64::from(i32::MIN), i64::from(i32::MAX)),
    ] {
        assert!(audit.bounds.contains(&range), "missing bounds {range:?}");
    }
    jsonschema::draft202012::meta::validate(value).expect("validate Draft 2020-12 metaschema");
    let bad = json!({"type":"integer","format":"uint16","x-foo":true});
    audit.visit(&bad, &bad);
    for key in ["format", "x-foo"] {
        assert!(
            audit.issues.iter().any(|issue| issue == key),
            "missed {key}"
        );
    }
}

#[test]
fn older_schemas_are_frozen() {
    let published = schema_dir()
        .and_then(|dir| schema_files(&dir))
        .expect("inventory");
    assert!(inventory_matches(published, FROZEN_SCHEMAS));
    let name = "scene-document-0.9.schema.json";
    let old = filename_version(name).expect("old version");
    let mut doc = json!({"$id":schema_id(old),"title":schema_title(old),
        "properties":{"version":old.acceptance_schema()}});
    let original = doc.to_string();
    let hash = blake3::hash(original.as_bytes()).to_hex();
    let frozen = [(name, hash.as_str())];
    *doc.pointer_mut("/properties/version").expect("version") =
        SUPPORTED_VERSION.acceptance_schema().as_value().clone();
    let wrong = doc.to_string();
    let scratch = env!("CARGO_TARGET_TMPDIR");
    let parent = Dir::open_ambient_dir(scratch, ambient_authority()).expect("scratch");
    let path = format!("schema-history-{}", std::process::id());
    parent.create_dir(&path).expect("create history");
    let dir = parent.open_dir(path).expect("open history");
    let capture = || -> io::Result<_> {
        dir.write(schema_file_name(SUPPORTED_VERSION), current_bytes()?)?;
        let missing = schema_files(&dir)?;
        let record = |bytes: &str| {
            dir.write(name, bytes)?;
            schema_files(&dir)
        };
        Ok([
            missing,
            record(&original)?,
            record(&format!("{original}\n"))?,
            record(&wrong)?,
        ])
    };
    let result = capture();
    dir.remove_open_dir_all().expect("clean history");
    let [missing, valid, tampered, mismatched] = result.expect("capture history");
    assert!(!inventory_matches(missing, &frozen), "missing file");
    assert!(inventory_matches(valid.clone(), &frozen), "valid history");
    assert!(!inventory_matches(valid, &[]), "unlisted file");
    assert!(!inventory_matches(tampered, &frozen), "modified bytes");
    let digest = blake3::hash(wrong.as_bytes()).to_hex();
    assert!(!inventory_matches(mismatched, &[(name, digest.as_str())]));
}
