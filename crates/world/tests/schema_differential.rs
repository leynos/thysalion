//! Compare independent JSON validation with the loader on generated and edited scenes.

#[path = "support/mutations.rs"]
mod mutations;
#[path = "support/schema.rs"]
mod schema;
#[path = "support/strategy.rs"]
mod strategy;
mod support;

use std::{io::Write as _, sync::Arc};

use proptest::{prelude::*, test_runner::TestRunner};
use thysalion_world::{
    codec::Encoding,
    loader::{SceneLoadError, SceneLoader},
    scene::{document::SceneDocument, palette::MAX_PALETTE_ENTRIES},
    source::MemorySceneSource,
};

/// Supply the single resource referenced by the coverage document.
fn loader() -> SceneLoader {
    let mut source = MemorySceneSource::new();
    source.insert("knowledge/minimal.trig", Vec::new());
    SceneLoader::new(Arc::new(source))
}

/// Distinguish invalid syntax and local rules from cross-document constraints.
#[derive(Debug, Ord, PartialOrd, Eq, PartialEq, Clone, Copy)]
enum Verdict {
    /// No fatal diagnostic.
    Accepted,
    /// Rejected by the decoder.
    Malformed,
    /// Independent of resources and other records.
    Local,
    /// Only the loader has sufficient context.
    Semantic,
}

/// Preserve the loader's phase ordering when assigning the expected verdict.
fn classify(loader: &SceneLoader, bytes: &[u8]) -> Verdict {
    match loader.load_bytes(bytes, Encoding::Json) {
        Ok(_) => Verdict::Accepted,
        Err(SceneLoadError::Malformed { .. }) => Verdict::Malformed,
        Err(error)
            if error
                .diagnostics()
                .iter()
                .any(|d| schema::structural(Some(d.code().as_str()))) =>
        {
            Verdict::Local
        }
        Err(_) => Verdict::Semantic,
    }
}

/// Undo the field annotations on the untransformed derive for the negative control.
fn raw_validator() -> Option<jsonschema::Validator> {
    let mut raw = schemars::schema_for!(SceneDocument).to_value();
    for (_, path, key) in schema::LOCAL_RULES {
        raw.pointer_mut(path)?.as_object_mut()?.remove(key);
    }
    for axis in ["x", "y", "z"] {
        let path = format!("/$defs/ExtentDocument/properties/{axis}");
        *raw.pointer_mut(&path)? = schemars::schema_for!(u32).to_value();
    }
    *raw.pointer_mut("/properties/chunk_size")? = schemars::schema_for!(u32).to_value();
    *raw.pointer_mut("/$defs/VoxelRunDocument/properties/length")? =
        schemars::schema_for!(u32).to_value();
    *raw.pointer_mut("/$defs/EmissionDocument/properties/intensity")? =
        schemars::schema_for!(u8).to_value();
    *raw.pointer_mut("/properties/version")? =
        schemars::schema_for!(thysalion_world::scene::document::DocumentVersion).to_value();
    jsonschema::validator_for(&raw).ok()
}

#[test]
fn single_mutations_agree() {
    let document = mutations::coverage().expect("coverage");
    let loader = loader();
    let bytes = serde_json::to_vec(&document).expect("encode");
    assert!(
        !loader
            .load_bytes(&bytes, Encoding::Json)
            .expect("coverage loads")
            .has_warnings(),
        "clean base"
    );
    let validator = schema::validator().expect("schema");
    let control = raw_validator().expect("unannotated control");
    let mut sites = Vec::new();
    mutations::sites(&document, "", &mut sites);
    let mut totals = std::collections::BTreeMap::new();
    let mut differences = Vec::new();
    let mut control_failed = false;
    for (path, node) in sites {
        for replacement in mutations::replacements(node) {
            let mut edited = document.clone();
            *edited.pointer_mut(&path).expect("existing path") = replacement;
            let verdict = classify(&loader, &serde_json::to_vec(&edited).expect("encode"));
            *totals.entry(verdict).or_insert(0_u32) += 1;
            let expected = matches!(verdict, Verdict::Accepted | Verdict::Semantic);
            control_failed |= control.is_valid(&edited) != expected;
            if validator.is_valid(&edited) != expected {
                differences.push(format!("{path}={:?} {verdict:?}", edited.pointer(&path)));
            }
        }
    }
    writeln!(std::io::stdout(), "schema verdicts: {totals:?}").expect("write tallies");
    assert!(control_failed, "raw generator must diverge");
    assert_eq!(totals.len(), 4, "all verdicts");
    assert!(differences.is_empty(), "divergences: {differences:?}");
}

#[test]
fn oversized_palette_is_local() {
    let mut document = support::minimal_document();
    let air = document.palette.first().expect("air").clone();
    document.palette.resize(MAX_PALETTE_ENTRIES + 1, air);
    let bytes = serde_json::to_vec(&document).expect("encode");
    assert_eq!(classify(&loader(), &bytes), Verdict::Local, "loader limit");
    let value = serde_json::from_slice(&bytes).expect("parse");
    assert!(
        !schema::validator().expect("schema").is_valid(&value),
        "palette limit"
    );
}

#[test]
fn generated_documents_preserve_soundness() {
    let validator = schema::validator().expect("schema");
    let loader = loader();
    let rejected = std::cell::Cell::new(0);
    let mut runner = TestRunner::new(ProptestConfig {
        cases: 256,
        ..ProptestConfig::default()
    });
    runner
        .run(
            &(strategy::scene_document(), any::<bool>()),
            |(mut doc, bias)| {
                // The wire generator's graph lacks a namespace. Exercise the
                // same generated name and lighting on a valid scene as well.
                let mut valid = support::minimal_document();
                valid.name = doc.name.clone();
                valid.lighting = doc.lighting.clone();
                let bytes = serde_json::to_vec(&valid)?;
                prop_assert_eq!(
                    classify(&loader, &bytes),
                    Verdict::Accepted,
                    "loadable control"
                );
                prop_assert!(
                    validator.is_valid(&serde_json::from_slice(&bytes)?),
                    "false rejection"
                );
                if bias {
                    doc.chunk_size = 16;
                }
                let value = serde_json::to_value(doc)?;
                if !validator.is_valid(&value) {
                    rejected.set(rejected.get() + 1);
                    prop_assert_ne!(
                        classify(&loader, &serde_json::to_vec(&value)?),
                        Verdict::Accepted,
                        "unsound"
                    );
                }
                Ok(())
            },
        )
        .expect("schema cannot reject loadable scenes");
    assert!(rejected.get() >= 26, "exercise rejection");
}

#[test]
fn every_schema_leaf_is_mutated() {
    let schema = thysalion_world::scene::schema::scene_document_schema().expect("schema");
    let mut expected = std::collections::BTreeSet::new();
    mutations::leaves(schema.as_value(), schema.as_value(), "", &mut expected);
    let doc = mutations::coverage().expect("coverage");
    let mut sites = Vec::new();
    mutations::sites(&doc, "", &mut sites);
    let mut observed = std::collections::BTreeSet::new();
    for (path, value) in sites {
        if value.is_object() || value.is_array() {
            continue;
        }
        let key = path
            .split('/')
            .map(|s| match s {
                "base" | "child" | "0" | "1" | "2" => "*",
                other => other,
            })
            .collect::<Vec<_>>()
            .join("/");
        observed.insert(key);
    }
    assert_eq!(observed, expected, "representative per schema location");
}
