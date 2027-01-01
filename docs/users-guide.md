# User Guide

This guide explains how to use the generated Thysalion project after rendering
it from the template.

## Generated Tooling

Generated projects use Rust 2024, a pinned nightly toolchain, strict lint
settings, and documented starter code. Library projects render `src/lib.rs`.
Application projects render `src/main.rs`, `src/lib.rs`, release automation, and
`[package.metadata.binstall]` metadata for binary installation.

For source builds, see the [developer's guide](developers-guide.md) for the
development, coverage, and release build routes.

## Makefile Targets

The generated `Makefile` exposes these public targets:

- `make all` runs formatting checks, linting, tests, and spelling checks.
- `make check-fmt` verifies Rust formatting.
- `make lint` runs the docstring gate, then rustdoc, Clippy, and Whitaker with
  warnings denied.
- `make interrogate` fails on any undocumented Python definition under
  `scripts`. It runs Interrogate on Python 3.14 through `uv`.
- `make test` runs `cargo nextest run` when cargo-nextest is installed and
  falls back to `cargo test` otherwise. All projects also run doctests.
- `make build` builds the debug target.
- `make release` builds the release target.
- `make coverage` writes `lcov.info` using `cargo llvm-cov` and `lld`.
- `make audit` derives the Rust workspace root with `cargo metadata` and runs
  `cargo audit` once from that root.
- `make markdownlint` checks Markdown files and enforces en-GB-oxendict
  spelling.
- `make spelling` runs the shared `typos-config-builder` gate, which
  regenerates `typos.toml` from the live shared dictionary and the
  `typos.local.toml` overlay and then checks the prose.
- `make nixie` validates Mermaid diagrams.

On Linux, run `make install-build-tools` before source builds; install clang
separately. Install `python3` and `cargo-audit` to run the full generated
workflow.

- `make demo` runs a capability demonstration binary (`DEMO=empty` by
  default, so `make demo DEMO=empty` and `make demo` are equivalent).
- `make schema` regenerates the current scene schema.
- `make schema-check` compares the committed bytes with fresh output.
- `make schema-validate` checks all shipped scene documents without Cargo.
- `make scenes` compiles the fixture scenes under `assets/scenes/src/` into
  the committed `assets/scenes/*.scene.json` documents; most contributors will
  not need to run it directly.

## Running the demos

Thysalion ships one runnable demonstration binary per capability spike. The
first is `demo-empty`: it opens a window, renders a ground plane from the
isometric camera, and reports live diagnostics.

<!-- tested-example: demo-launch -->
```sh
make demo            # runs demo-empty
make demo DEMO=empty # explicit form; later demos use their own names
```

Inside any demo:

- `Q` and `E` rotate the view anticlockwise and clockwise through the
  four camera quadrants; the camera settles smoothly rather than snapping.
- `+`/`-` or the mouse wheel zoom in and out within the demo's bounds.
- `F3` shows or hides the diagnostics overlay (frames per second, frame
  time, and simulation tick time once a simulation exists — until then it reads
  `tick: n/a`).
- `F12` (on release) saves a screenshot to
  `screenshots/<demo>-<timestamp>-<sequence>.png` and logs the absolute path.
  Screenshots capture the settled view; immediately after a camera move the
  image can trail the screen by one frame, so pause briefly before capturing.

The binding table is defined once in the harness source
(`thysalion_harness::input::KEY_BINDINGS`, plus
`thysalion_harness::input::SCREENSHOT_KEY` for `F12`, which is kept separate
because screenshots trigger on key release); if this list ever disagrees with
the code, the code wins and this guide needs updating.

## Validating a scene without the engine

For maintainers with Rust installed, these direct publisher commands regenerate
the file and then check it from the repository root.

<!-- tested-example: scene-schema-publisher -->
```sh
cargo run -p thysalion-world --example scene-schema -- --write schemas --expect-version 1.0
cargo run -p thysalion-world --example scene-schema -- --check schemas --expect-version 1.0
```

From the repository root, check a JSON scene with
[check-jsonschema](https://check-jsonschema.readthedocs.io/).

<!-- tested-example: scene-schema-validation -->
```sh
uvx --from check-jsonschema==0.38.0 check-jsonschema \
  --schemafile schemas/scene-document-1.0.schema.json \
  assets/scenes/keep-interior.scene.json
```

For inline diagnostics, add this association to the VS Code workspace settings.
It leaves the scene document unchanged.

<!-- tested-example: scene-schema-editor -->
```json
{
  "json.schemas": [{
    "fileMatch": ["*.scene.json"],
    "url": "./schemas/scene-document-1.0.schema.json"
  }]
}
```

The schema covers JSON only. It can catch a misaligned dimension, but a
reference to a missing palette entry still needs the engine check below.

## Checking a scene

Thysalion ships four fixture scenes as committed JSON under `assets/scenes/`.
To check one for validity, run:

<!-- tested-example: scene-check -->
```sh
cargo run -p thysalion-world --example scene-check -- \
    assets/scenes/keep-interior.scene.json
```

Pass `--json` for structured output, `--strict` to treat warnings as failures,
`--stats` to include voxel, run, and byte measurements, or `--help` for the
full option list. The developer guide's "Scene fixtures" section and
[World plane architecture](world-plane-architecture.md) cover the format itself
and how to read a diagnostic report.

### Rust consumers

The [0.2.0 migration note](migrations/0.2.0.md#published-schema-api) describes
the additive schema API. Existing scene files remain valid.

The validated palette API uses `scene::palette::FacePassability` for each face
of `scene::palette::Passability` instead of a bare boolean. Convert values with
`FacePassability::from(true)` (or `false`) and read them with `is_passable`.
The document API still encodes six flat booleans, so scene files and their
schema are unchanged and the scene format version does not change. See the
[scene document API](developers-guide.md#scene-document-api) for the
distinction between document and validated palette values. The
[0.1.0 to 0.2.0 migration note](migrations/0.2.0.md) lists both Rust API
changes.
