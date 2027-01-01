//! The published schema accepts shipped scenes and only semantic corruptions.

#[path = "support/corrupt_classes.rs"]
mod classes;
#[path = "support/schema.rs"]
mod schema;

use std::collections::{BTreeMap, BTreeSet};

use cap_std::{ambient_authority, fs_utf8::Dir};
use rstest::rstest;
use serde_json::Value;
use thysalion_test_support::scenes::{FIXTURE_NAMES, scene_dir};
use thysalion_world::{
    grid::DESIGN_CHUNK_SIZE,
    scene::{
        palette::{LightEmission, MAX_PALETTE_ENTRIES},
        schema::scene_document_schema,
    },
};

#[rstest]
fn shipped_scene_validates(#[values(0, 1, 2, 3)] index: usize) {
    let name = FIXTURE_NAMES.get(index).expect("fixture name");
    let bytes = scene_dir()
        .expect("scene directory")
        .read(format!("{name}.scene.json"))
        .expect("fixture");
    let value = serde_json::from_slice(&bytes).expect("scene JSON");
    assert!(
        schema::validator().expect("validator").is_valid(&value),
        "{name}"
    );
}

#[test]
fn corrupt_fixture_verdict_matches_classification() {
    let dir = Dir::open_ambient_dir("tests/fixtures/corrupt", ambient_authority())
        .expect("corrupt directory");
    let validator = schema::validator().expect("validator");
    let mut files = BTreeSet::new();
    let mut mismatches = Vec::new();
    let mut rejected = 0;
    for (name, code) in classes::CLASSES.iter().copied().chain(
        classes::WARNINGS
            .iter()
            .map(|&(name, code)| (name, Some(code))),
    ) {
        let file = format!("{name}.scene.json");
        let bytes = dir.read(&file).expect("fixture");
        let valid = serde_json::from_slice(&bytes).is_ok_and(|value| validator.is_valid(&value));
        if valid == schema::structural(code) {
            mismatches.push(name);
        }
        rejected += usize::from(!valid);
        files.insert(file);
    }
    assert!(mismatches.is_empty(), "wrong verdicts: {mismatches:?}");
    assert_eq!(rejected, 19, "structural fixtures");
    assert_eq!(files.len() - rejected, 20, "semantic and warning fixtures");
    let actual = dir
        .read_dir(".")
        .expect("inventory")
        .map(|entry| entry.expect("entry").file_name().expect("name"))
        .filter(|file| file.ends_with(".scene.json"))
        .collect::<BTreeSet<_>>();
    assert_eq!(files, actual, "fixture manifest");
}

/// Include type widths and arities so an extra restriction anywhere is visible.
fn schema_constraints(root: &Value) -> BTreeMap<String, Value> {
    let mut sites = Vec::new();
    schema::sites(root, "", &mut sites);
    sites
        .into_iter()
        .filter(|(path, _)| !path.ends_with("/description"))
        .filter(|(_, node)| match node {
            Value::Object(map) => map.is_empty(),
            Value::Array(items) => items.is_empty(),
            _ => true,
        })
        .map(|(path, node)| (path, node.clone()))
        .collect()
}

#[test]
fn local_rules_match_the_schema() {
    let schema = scene_document_schema().expect("schema");
    let constraints: BTreeMap<_, _> =
        serde_json::from_str(include_str!("fixtures/schema-constraints.json"))
            .expect("reviewed wire and local constraints");
    assert_eq!(schema_constraints(schema.as_value()), constraints);
    for (path, key, value) in [
        ("/properties/chunk_size", "multipleOf", Value::from(3)),
        ("/properties/name", "const", Value::from("restricted")),
    ] {
        let mut extra = schema.as_value().clone();
        extra
            .pointer_mut(path)
            .and_then(Value::as_object_mut)
            .expect("constraint target")
            .insert(key.into(), value);
        assert_ne!(schema_constraints(&extra), constraints, "{path}/{key}");
    }
    let expected = [
        u64::from(thysalion_world::scene::document::SUPPORTED_VERSION.major),
        u64::from(DESIGN_CHUNK_SIZE),
        1,
        u64::from(DESIGN_CHUNK_SIZE),
        1,
        MAX_PALETTE_ENTRIES as u64,
        u64::from(LightEmission::MAX_INTENSITY),
        1,
    ];
    for ((code, path, key), limit) in schema::LOCAL_RULES.into_iter().zip(expected) {
        let node = schema.as_value().pointer(path).expect("rule target");
        assert_eq!(node.get(key).and_then(Value::as_u64), Some(limit), "{code}");
    }
}

#[test]
fn structural_rejections_snapshot() {
    let dir = Dir::open_ambient_dir("tests/fixtures/corrupt", ambient_authority())
        .expect("corrupt directory");
    let validator = schema::validator().expect("validator");
    let mut summary = BTreeMap::new();
    for &(name, code) in classes::CLASSES {
        if !schema::structural(code) {
            continue;
        }
        let bytes = dir
            .read(format!("{name}.scene.json"))
            .expect("read fixture");
        let Ok(value) = serde_json::from_slice(&bytes) else {
            assert_eq!(name, "truncated-json", "only syntax error");
            summary.insert(name, vec!["<unparseable>".to_owned()]);
            continue;
        };
        let paths = validator
            .evaluate(&value)
            .iter_errors()
            .map(|e| e.instance_location.to_string())
            .collect::<BTreeSet<_>>();
        let leaves = paths
            .iter()
            .filter(|p| !paths.iter().any(|q| q.starts_with(&format!("{p}/"))))
            .cloned()
            .collect::<Vec<_>>();
        assert!(!leaves.is_empty(), "no failure at {name}");
        summary.insert(name, leaves);
    }
    insta::assert_snapshot!(serde_json::to_string_pretty(&summary).expect("serialize paths"));
}
