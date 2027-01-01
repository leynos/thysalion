//! Write or check the versioned scene document JSON Schema.
//!
//! ```text
//! cargo run -p thysalion-world --example scene-schema -- \
//!     --write schemas --expect-version 1.0
//! ```

use std::{
    fmt::Display,
    io::{self, Write as _},
    process,
};

use camino::{Utf8Path, Utf8PathBuf};
use cap_std::{ambient_authority, fs_utf8::Dir};
use thysalion_world::scene::{
    document::SUPPORTED_VERSION,
    schema::{self, ArtefactStatus},
};

/// Parses the command and returns the status the caller should observe.
fn main() -> process::ExitCode {
    let result = match parse_args(std::env::args().skip(1)) {
        Ok((write, path)) => run(write, &path),
        Err(problem) => status(problem, 64),
    };
    match result {
        Ok(code) => code,
        Err(error) => failure(format!("I/O or rendering failure: {error}"), 2),
    }
}

/// Checks the fixed command shape and the schema version before opening files.
fn parse_args(args: impl IntoIterator<Item = String>) -> Result<(bool, Utf8PathBuf), String> {
    let words: Vec<_> = args.into_iter().collect();
    let [action, path, flag, version] = words.as_slice() else {
        return Err(
            "usage: scene-schema (--write | --check) <schemas-dir> --expect-version M.m".into(),
        );
    };
    let write = match action.as_str() {
        "--write" => true,
        "--check" => false,
        _ => return Err("expected --write or --check".into()),
    };
    if flag != "--expect-version" {
        return Err("expected --expect-version M.m".into());
    }
    if version != &SUPPORTED_VERSION.to_string() {
        return Err(format!("expected document version {SUPPORTED_VERSION}"));
    }
    Ok((write, Utf8PathBuf::from(path.as_str())))
}

/// Runs the requested operation inside the caller-selected directory.
fn run(write: bool, path: &Utf8Path) -> io::Result<process::ExitCode> {
    let directory = Dir::open_ambient_dir(path, ambient_authority())?;
    let name = schema::schema_file_name(SUPPORTED_VERSION);
    if write {
        let rendered = schema::render_scene_document_schema().map_err(io::Error::other)?;
        directory.write(&name, rendered.as_bytes())?;
        return Ok(process::ExitCode::SUCCESS);
    }
    let committed = match directory.read(&name) {
        Ok(committed) => committed,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return status(format!("missing {name}"), 1);
        }
        Err(error) => return Err(error),
    };
    match schema::compare_artefact(&committed) {
        Ok(ArtefactStatus::Current) => {
            writeln!(
                io::stdout().lock(),
                "scene-schema: {} is current",
                path.join(&name)
            )?;
            Ok(process::ExitCode::SUCCESS)
        }
        Ok(ArtefactStatus::Stale) => status(format!("{name} is stale"), 1),
        Err(error) => Err(io::Error::other(error)),
        _ => status("unsupported schema status", 2),
    }
}

/// Writes a diagnostic and returns its documented process status.
fn status(message: impl Display, code: u8) -> io::Result<process::ExitCode> {
    writeln!(io::stderr().lock(), "scene-schema: {message}")?;
    Ok(process::ExitCode::from(code))
}

/// Converts an unreportable output failure into the I/O exit status.
fn failure(message: impl Display, code: u8) -> process::ExitCode {
    drop(writeln!(io::stderr().lock(), "scene-schema: {message}"));
    process::ExitCode::from(code)
}

#[cfg(test)]
mod tests {
    //! Exercise each argument guard independently of filesystem access.
    use super::*;
    #[rstest::rstest]
    #[case("--write dir --expect-version 1.0", Some(true))]
    #[case("--check dir --expect-version 1.0", Some(false))]
    #[case("--check dir --expect-version", None)]
    #[case("--read dir --expect-version 1.0", None)]
    #[case("--write dir --version 1.0", None)]
    #[case("--write dir --expect-version 2.0", None)]
    fn arguments(#[case] input: &str, #[case] mode: Option<bool>) {
        let parsed = parse_args(input.split_whitespace().map(str::to_owned));
        assert_eq!(parsed.ok(), mode.map(|write| (write, "dir".into())));
    }
}
