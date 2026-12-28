//! Each scenario owns its document, compiled publication and last verdict.

use std::io;

use cap_std::{ambient_authority, fs_utf8::Dir};
use rstest_bdd_harness::{HarnessAdapter, HarnessError, HarnessResult, ScenarioRunRequest};
use serde_json::Value;
use thysalion_world::scene::{document::SUPPORTED_VERSION, schema::schema_file_name};

/// Per-scenario context. A parse failure has no schema error paths.
pub struct SchemaSession {
    /// Identifier read from disk.
    pub id: Value,
    /// Original input for loader comparisons.
    pub bytes: Vec<u8>,
    /// None denotes a JSON parse failure.
    pub errors: Option<Vec<String>>,
    /// Offline validator for the selected version.
    validator: jsonschema::Validator,
}

impl SchemaSession {
    /// Compile the actual artefact rather than calling the emitter.
    fn open() -> io::Result<Self> {
        let dir = Dir::open_ambient_dir("../../schemas", ambient_authority())?;
        let schema: Value =
            serde_json::from_slice(&dir.read(schema_file_name(SUPPORTED_VERSION))?)?;
        let validator =
            jsonschema::validator_for(&schema).map_err(|e| io::Error::other(e.to_string()))?;
        Ok(Self {
            id: schema.get("$id").cloned().unwrap_or_default(),
            bytes: Vec::new(),
            errors: None,
            validator,
        })
    }

    /// Keep instance paths without validator-specific wording.
    pub fn validate(&mut self, doc: &Value) {
        self.errors = Some(
            self.validator
                .iter_errors(doc)
                .map(|e| e.instance_path().to_string())
                .collect(),
        );
    }
}

/// Isolate the last verdict between examples.
#[derive(Default)]
pub struct SchemaHarness;

impl HarnessAdapter for SchemaHarness {
    type Context = SchemaSession;
    fn run<T>(&self, request: ScenarioRunRequest<'_, Self::Context, T>) -> HarnessResult<T> {
        Ok(request.run(SchemaSession::open().map_err(HarnessError::RuntimeBuildFailed)?))
    }
}
