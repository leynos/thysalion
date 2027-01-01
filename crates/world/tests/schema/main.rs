//! Behavioural contract for editor validation without the engine.

mod support;

use std::sync::Arc;

use cap_std::{ambient_authority, fs_utf8::Dir};
use rstest_bdd_macros::{given, scenario, then, when};
use serde_json::{Value, json};
use support::{SchemaHarness, SchemaSession};
use thysalion_world::{codec::Encoding, loader::SceneLoader, source::MemorySceneSource};

#[given("the shipped fixture scene \"{scene}\"")]
fn shipped(
    #[from(rstest_bdd_harness_context)] s: &mut SchemaSession,
    scene: String,
) -> Result<(), std::io::Error> {
    s.bytes = thysalion_test_support::scenes::scene_dir()?.read(format!("{scene}.scene.json"))?;
    Ok(())
}

#[given("the corrupt fixture \"{name}\"")]
fn corrupt(
    #[from(rstest_bdd_harness_context)] s: &mut SchemaSession,
    name: String,
) -> Result<(), std::io::Error> {
    let dir = Dir::open_ambient_dir("tests/fixtures/corrupt", ambient_authority())?;
    s.bytes = dir.read(format!("{name}.scene.json"))?;
    Ok(())
}

#[when("it is validated against the committed schema")]
fn validate(#[from(rstest_bdd_harness_context)] s: &mut SchemaSession) {
    if let Ok(value) = serde_json::from_slice(&s.bytes) {
        s.validate(&value);
    }
}

#[when("it is validated as version {major:u16}.{minor:u16}")]
fn versioned(
    #[from(rstest_bdd_harness_context)] s: &mut SchemaSession,
    major: u16,
    minor: u16,
) -> Result<(), String> {
    let mut doc: Value = serde_json::from_slice(&s.bytes).map_err(|e| e.to_string())?;
    *doc.get_mut("version").ok_or("missing version")? = json!({"major":major,"minor":minor});
    s.validate(&doc);
    Ok(())
}

#[then("its identifier names document version 1.0")]
fn id(#[from(rstest_bdd_harness_context)] s: &SchemaSession) {
    assert_eq!(
        s.id, "https://thysalion.df12.net/schemas/scene-document-1.0.schema.json",
        "published identifier"
    );
}

#[then("version acceptance is {accepted}")]
fn version_verdict(#[from(rstest_bdd_harness_context)] s: &SchemaSession, accepted: bool) {
    assert_eq!(
        s.errors.as_ref().map(Vec::is_empty),
        Some(accepted),
        "version verdict"
    );
}

#[then("validation succeeds")]
fn succeeds(#[from(rstest_bdd_harness_context)] s: &SchemaSession) {
    assert!(
        s.errors.as_ref().is_some_and(Vec::is_empty),
        "errors: {:?}",
        s.errors
    );
}

#[then("validation fails at or below \"{prefix}\"")]
fn fails(#[from(rstest_bdd_harness_context)] s: &SchemaSession, prefix: String) {
    assert!(
        s.errors
            .iter()
            .flatten()
            .any(|p| p == &prefix || p.starts_with(&format!("{prefix}/"))),
        "expected {prefix}"
    );
}

#[then("loading the same document fails with \"{code}\"")]
fn semantic(#[from(rstest_bdd_harness_context)] s: &SchemaSession, code: String) {
    let loader = SceneLoader::new(Arc::new(MemorySceneSource::new()));
    let result = loader.load_bytes(&s.bytes, Encoding::Json);
    assert!(
        result.err().is_some_and(|error| error
            .diagnostics()
            .iter()
            .any(|d| d.code().as_str() == code)),
        "expected {code}"
    );
}

#[then("the document is rejected as unparseable")]
fn unparseable(#[from(rstest_bdd_harness_context)] s: &SchemaSession) {
    assert!(s.errors.is_none(), "unexpected parse success");
}

#[scenario(path = "tests/features/scene_schema.feature", index = 0, harness = SchemaHarness)]
fn versions(major: u16, minor: u16, accepted: bool) {}

#[scenario(path = "tests/features/scene_schema.feature", index = 1, harness = SchemaHarness)]
fn fixtures(scene: String) {}

#[scenario(path = "tests/features/scene_schema.feature", index = 2, harness = SchemaHarness)]
fn overflow() {}

#[scenario(path = "tests/features/scene_schema.feature", index = 3, harness = SchemaHarness)]
fn unaligned() {}

#[scenario(path = "tests/features/scene_schema.feature", index = 4, harness = SchemaHarness)]
fn semantic_fault() {}

#[scenario(path = "tests/features/scene_schema.feature", index = 5, harness = SchemaHarness)]
fn truncated() {}
