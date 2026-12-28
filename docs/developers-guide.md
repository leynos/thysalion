# Developer Guide

This guide explains the contributor workflow for the generated Thysalion
project.

## Local Workflow

Use `make all` as the public entrypoint for formatting, linting, and tests.
`make lint` runs the docstring gate, then rustdoc, Clippy, and Whitaker.
`make interrogate` is that gate: it runs Interrogate `1.7.0` through `uv` on
Python 3.14 over `scripts` (set `INTERROGATE_TARGETS` to add a directory), with
Interrogate's default exclusions. It fails when the tool exits non-zero and
also when the verbose report holds any `MISSED` row, because the percentage is
rounded to one decimal place and would pass a lone gap. A `grep` failure while
scanning the report also fails the gate. `make test` prefers
`cargo nextest run` and falls back to `cargo test` when cargo-nextest is not
available. `make audit` derives the Rust workspace root with `cargo metadata`,
logs workspace member manifests, and runs `cargo audit` once from the workspace
root. `make coverage` uses `cargo llvm-cov` with `lld`.

`ci.yml` runs `headless-test` with `make test` on every branch push and manual
`workflow_dispatch`. Its `pull_request`-only `build-test` job runs coverage on
each merge result and runs doctests in a step of its own with
`cargo test --doc --workspace --all-features`. The repository used to carry an
`act-validation.yml` workflow that ran `make test WITH_ACT=1`, but nothing reads
`WITH_ACT` and no test is gated on Act, so that workflow ran the whole suite a
second time and was removed. `make test` passes `--all-features`. The
`thysalion-demos/demo-empty` feature gates the `demo-empty` binary through
`required-features`, and `thysalion-test-support/bevy` enables the shared
Bevy-backed harness, so both coverage steps pass these features and select the
same tests as `make test`. `tests/workflow_suite_contract.rs` holds the split,
including that coverage enables every declared feature.

`coverage-main.yml` measures coverage on pushes to `main` and supports manual
dispatch. Its `codescene` environment admits `main` alone, and the upload step
also checks that `github.ref` is `refs/heads/main`. It is the only CodeScene
caller. `ci.yml` measures pull-request merge results for their own ratchet, at
the same `generate-coverage` revision with `publish-artefact: 'false'`, and
names no CodeScene token, host, or command. The publisher job runs in the
`codescene` environment, which admits `main` alone and holds `CS_ACCESS_TOKEN`
as an environment secret. The `Check CodeScene token` step (id
`codescene-token`) runs exactly
`echo "available=${{ secrets.CS_ACCESS_TOKEN != '' }}" >> "$GITHUB_OUTPUT"`,
with no `if:` and no `env`. The upload runs only when that output is `true` and
`github.ref` is `refs/heads/main`, takes the token as its `access-token` input
so the workflow binds it in no `env` of its own, and uploads with
`mode: upload` and no checksum input. Publisher runs share the concurrency group
`coverage-main-${{ github.ref }}` with `cancel-in-progress: false`: a running
publisher is never cancelled, and a newer trigger replaces an older pending
run, so the newest trigger's run is the one that publishes. A merge made by the
Dependabot automerge workflow's `GITHUB_TOKEN` fires no push event, so it
publishes nothing until a dispatch from `main` or the next push.
`make test-workflow-contracts` holds this shape by running
`cv005-contracts check`, the shared contract library in `leynos/shared-actions`
(`packages/cv005-contracts`), from the full commit named by
`CV005_CONTRACTS_REF` in the Makefile; CI runs it in a "Check the CV-005
contracts" step and `make all` includes it. A fix to a rule reaches this
repository as a pin bump. The target needs `uv`, which fetches the Python 3.13
the library runs under, and `.github/cv005.toml` holds the repository's only
parameter. [`tests/cv005_wiring.rs`](../tests/cv005_wiring.rs) fails if the pin
is not a full commit, the target stops running the pinned checker, the
repository parameter is wrong, `make all` drops the target or CI stops running
it. The decision is recorded in
[ADR 007](adrs/adr-0007-adopt-the-shared-cv005-contract-library.md).

### Continuous integration triggers

`ci.yml` runs its `headless-test` job on every branch push and its `build-test`
job for each `pull_request` merge result. The push job runs `make test` without
starting a coverage lane. The pull-request job covers fork contributions and
tests GitHub's synthetic merge commit. Same-repository pull requests can run
both jobs on distinct refs: `refs/heads/…` for the branch push and
`refs/pull/N/merge` for the merge result. `build-test` is scoped to
`pull_request`, with no same-repository skip; its direct coverage step has no
step-level `if:`. Manual dispatches select `headless-test`; `build-test`
remains pull-request-only.

The workflow-level `concurrency` group is keyed on workflow and ref, with
`cancel-in-progress: true`. A manual dispatch and a push to the same branch
share a ref, so a newer run can cancel the older one; the pull-request merge
ref is distinct and does not cancel the branch run. `tests/workflow_shape.rs`
asserts the headless job's push and manual-dispatch scope and that `build-test`
has no same-repository skip and retains the pull-request merge-result run.

`tests/workflow_shape.rs` asserts the trigger, concurrency, and merge-result
shape without depending on literal action SHA values; see "Workflow pins and
Dependabot" below for why that distinction matters.

Workflow and build-route contract readers use private types for values with
distinct meanings, such as a YAML field, job location, or evaluated command.
Keep those types within the integration-test contract that owns their parser;
share them only when another concrete caller needs the same interpretation.
Contract readers verify repository configuration and do not form application
interfaces.

## Fetching dependencies before tests

The stable-release configuration test starts its own `cargo`, and the coverage
run can start more. Cargo resolves dependencies while it holds the
package-cache lock in `$CARGO_HOME`, so a nested `cargo` that resolves cold can
wait on another repository's build for many minutes. The fix is to fetch once,
before any test starts, and to run the nested call offline:

- `make test` depends on the `fetch` target, which runs
  `cargo fetch --locked`. A failed fetch stops the run.
- `ci.yml` and `coverage-main.yml` run `cargo fetch --locked` as an
  unconditional step before the coverage-flag guard, with no `|| true`. The
  guard must stay the step directly before coverage.
- The stable-release test sets `CARGO_NET_OFFLINE=true` after its environment
  removals. Its fixture has no dependencies.

Prepare a direct or offline run with `cargo fetch --locked` first. The estate
lint rule `nested-cargo-offline-tests` checks all three.

The trybuild binaries (`compile_time_contracts`, `passability_ui` and
`compile_fail`) compile the Bevy dependency graph inside their own timed test
on a cold target directory (about 290 s for `compile_fail` alone). `make test`
therefore prepares them first: it builds the test binaries with the suite's own
launcher, flags and `RUSTFLAGS` (`--no-run`, placed before `TEST_FLAGS` so a
caller's `--` separator still ends the arguments), then runs the three trybuild
binaries once under `--workspace --all-features`, the feature unification the
suite uses. `--no-run` alone leaves trybuild's own build tree empty. The
build-standard contract checks both commands. The estate lint rule
`nested-cargo-cold-build` (NC-010) checks the declaration.

## Tooling

Bare Cargo development builds discover `.cargo/config.toml`, which enables the
parallel `rustc` frontend (`-Zthreads=8`) and uses `mold` for Linux linking. It
leaves the `dev` profile on the default LLVM backend (see "Cranelift" below).
Cargo selects one `rustflags` source rather than merging them. Make recipes
that assign `RUSTFLAGS` therefore restate the development flags and warnings
policy. The build-routing contracts cover direct Cargo defaults and the
evaluated Make recipes.

On Linux, run `make install-build-tools` to install the pinned `mold` 2.41.0
binary and the components listed for the pinned toolchain in
`rust-toolchain.toml`, including `rustfmt`, `clippy`, `llvm-tools-preview`, and
`rust-analyzer`. Install clang separately, then run `make check-build-tools` to
verify the prerequisites. Build, test, lint, coverage, typecheck, and demo
targets run the preflight before compiling. The installer skips Linux-specific
linker setup on other platforms.

Coverage and Whitaker use explicit LLVM routing. Coverage replaces the
development linker flags with `lld` and sets LLVM for dev, test, and build
override profiles; its build-tool preflight still runs first. The linker path
falls back to the `ld.lld` shipped with the selected Rust toolchain when a
system `lld` is not on `PATH`. Whitaker clears inherited Rust flags, assigns
the literal `RUSTFLAGS="-D warnings"`, puts `~/.local/bin` first on `PATH` and
sets LLVM for its Cargo driver. CI installs the pinned build tools before the
coverage test suite because tests can reach the same Make preflight. The shared
`install-whitaker` action provisions its toolchain; the lint suite remains
rolling and does not use the repository's development flags.

Cognitive complexity is not gated by Clippy. Clippy's `cognitive_complexity`
scores code after macro expansion, so it counts branching a macro generated,
and neither `Cargo.toml` nor `clippy.toml` enables it. Whitaker's experimental
`macro_aware_cognitive_complexity` gates it at `max_complexity = 9`,
CodeScene's ceiling. `dylint.toml` opts in with
`[whitaker] experimental = ["macro_aware_cognitive_complexity"]`. Fix a finding
by extracting named helpers, never by raising the threshold. A Whitaker suite
installed before the lint existed (v0.2.12 or earlier) does not register it and
silently leaves the gate inactive, so rerun `whitaker-installer` to refresh the
suite after updating a checkout.

The pull-request-only `build-test` job runs doctests outside the Makefile, in a
standalone `Run doctests` step of `ci.yml` that calls `cargo test --doc`
directly, so the Makefile's `STANDARD_RUSTFLAGS` cannot reach it. The step
therefore assigns its own `RUSTFLAGS` with the frontend flag, the Linux linker
flag and `-D warnings`, because an assigned `RUSTFLAGS` replaces every
`rustflags` source in `.cargo/config.toml`. `tests/build_standard_contract.rs`
reads that step, scoped to the step itself, and fails if any of the three is
dropped.

Release builds clear development flags and build on the pinned nightly with
LLVM: `make release` and the release workflow's `cross build --release`. Cross
runs Cargo inside the build container rooted at `/project`, where Cargo reads
the repository's `.cargo/config.toml`, which no longer selects Cranelift.

Install `python3` and `cargo-audit` as well when running the full generated
workflow locally.

For local Markdown formatting and linting, run `make install-markdownlint` to
install `markdownlint-cli2` 0.22.1 with Bun. This exact package version matches
the immutable CI action pin
`DavidAnson/markdownlint-cli2-action@2df9e28eb87988518ef3880c34edad45d65b1668`.

### Cranelift

The estate standard is LLVM, so LLVM is the default backend here. The Cranelift
selection in `.cargo/config.toml` is commented out; the
`[unstable] codegen-backend` key and the `rustc-codegen-cranelift-preview`
component stay for an opt-in. See the
[concordat decision record](https://github.com/leynos/concordat/blob/main/docs/adrs/adr-0004-cranelift-is-not-part-of-the-rust-build-standard.md),
with review due 14 May 2027. An inherited `CARGO_PROFILE_*_CODEGEN_BACKEND`
variable can still select Cranelift outside the Make recipes, which clear it,
and Cranelift does not run destructors while unwinding, so under an opt-in no
test may rely on a caught panic releasing a guard. The release workflow builds
on the pinned nightly. Coverage and Whitaker select LLVM explicitly, since
Cranelift cannot instrument coverage and Whitaker's installer-managed toolchain
does not take a Cranelift opt-in.

### Development build footprint

The development profile sets `incremental = false` and `debug = 0` in
`Cargo.toml`. `.cargo/config.toml` also sets
`[unstable] embed-metadata = false`, the native Cargo key for nightlies from
2026-07-31. To debug, set `CARGO_PROFILE_DEV_DEBUG=true`; to rebuild
incrementally, set `CARGO_INCREMENTAL=1`.

## Lint baseline

The authoritative workspace Clippy, Rust and rustdoc tables live in
`Cargo.toml`. The root package and all six members inherit them through
`[lints] workspace = true`. They apply the Concordat Rust baseline at
`902d034d9da8e7ca33a0d4032770519dd1609de2`. This retains the repository's
stricter `unexpected_cfgs` check and `doc-valid-idents` list. The approved
environment-method policy is in `clippy.toml`.

`clippy.toml` sets thresholds of 4 arguments, 70 lines and 4 nested levels;
`dylint.toml` sets the cognitive complexity ceiling of 9. The `clippy.toml`
disallowed-method list requires environment reads to use an injected reader and
tests to use a stub environment instead of mutating process-global variables.
It requires an injected base-directory seam instead of changing the process
directory; subprocesses may use `Command::current_dir`. The seven methods come
from the maintainer-approved [Netsuke policy revision][netsuke-policy], tracked
for Concordat publication in
[concordat #157](https://github.com/leynos/concordat/issues/157). The frozen
Concordat revision does not yet contain that list. The required components in
`rust-toolchain.toml` include `clippy`, `rustfmt`, and `rust-analyzer`;
coverage also uses `llvm-tools-preview`.

Fix findings at source. Never add `#[allow]`. Use `#[expect]` only for
macro-expansion artefacts or floating-point arithmetic, with a reason. The
`allow-expect-in-tests` setting applies to recognized ordinary `#[test]` and
`#[rstest]` bodies; fixtures, BDD steps and helpers remain fallible.

## Scene document API

The document and validated palette APIs use separate passability types.
`scene::document::PassabilityDocument` is the wire representation. Its six
named fields use `PassabilityFaceDocument`, a transparent wrapper around a
boolean; the document type and wrapper carry the serde and schema derives used
for parsing and encoding. The wrapper keeps the JSON and schema values as six
flat booleans. Construct document fields with `PassabilityFaceDocument::new` or
convert a boolean with `.into()`, and read the value with `is_passable`.

`scene::palette::FacePassability` marks a boolean as the passability of one
named voxel face, and `scene::palette::Passability` groups the six values for
validated palette and pathfinding use. The domain marker's scope is those six
faces; do not reuse it for unrelated booleans. The domain types have no serde
or schema derives. `Palette::from_document` converts the wire marker to the
domain marker while building the validated palette.

When constructing domain values, convert booleans with `FacePassability::from`
(or `FacePassability::new`) and read them with `is_passable`.
`Passability::open` and `Passability::closed` provide uniform values for all
six faces. Rust consumers that previously assigned boolean literals directly to
domain `Passability` fields must convert each value to `FacePassability`.
Consumers constructing `PassabilityDocument` convert each boolean to
`PassabilityFaceDocument` instead. The Rust domain API changes, while JSON
remains six flat booleans and the scene format version does not change. The
[0.1.0 to 0.2.0 migration note](migrations/0.2.0.md) records the source
migration for both document and domain callers.

## Demo harness

Every capability demonstration binary in `crates/demos` builds on the shared
harness in `crates/harness` (`thysalion-harness`). The harness is a two-plugin
contract, decided in [ADR 005](adrs/adr-0005-workspace-crate-layout.md):

- `HarnessCorePlugin` is headless-safe: camera-rig state (`RigState`),
  input mapping, and diagnostics registration. It runs under `MinimalPlugins`
  with no window or graphics processing unit — this is what tests and the
  future continuous-integration scaffolding (roadmap step 1.3) consume. The
  core initializes the input resources it reads, so headless tests can inject
  synthetic key presses.
- `DemoHarnessPlugin` adds the windowed half: the orthographic-isometric
  camera entity (four yaw quadrants with a smooth settle, bounded zoom), the
  diagnostics overlay, and screenshot capture. It registers the core itself;
  demos add only `DemoHarnessPlugin`.

Configuration is supplied through `HarnessConfig::new(slug)` plus chainable
`with_*` methods. The struct is `#[non_exhaustive]`: new fields arrive with
defaults and never break existing demos. The `slug` names screenshot files; the
window title is presentation-only.

Harness systems run in the public `HarnessSet` system sets (`Core`, then
`Windowed`) in the `Update` schedule; order demo systems relative to those sets
rather than naming harness system functions.

Key bindings live in one place — `thysalion_harness::input::KEY_BINDINGS` (plus
`SCREENSHOT_KEY`, which fires on release) — and both guides reference that
table rather than duplicating it. `HarnessAction` is a buffered Bevy *message*
(multiple readers per frame) and is `#[non_exhaustive]`; match with a wildcard
arm.

Diagnostics flow through Bevy's `DiagnosticsStore` under the typed paths in
`thysalion_harness::diagnostics`. The `TICK_TIME` path (`thysalion/tick_time`)
is the seam the simulation plane writes from phase 4 (via the composition
root); the overlay shows `tick: n/a` until a measurement exists. Later counters
(for example, design §10.6's per-operator trace sizes) register additional
paths the same way.

To add a new demo: create `crates/demos/src/bin/demo-<name>.rs`, declare any
heavy dependencies `optional = true` behind a `demo-<name>` feature with
`required-features` on the `[[bin]]`, build a `HarnessConfig`, add
`DemoHarnessPlugin`, and spawn the demo's own content. Run it with
`make demo DEMO=<name>`; the target whitelists demo names derived from the
binaries on disk and rejects anything else before Cargo runs
(`tests/demo_guard.rs` pins that guard).

### Headless testing and the coverage boundary

Behavioural tests use `rstest-bdd` (0.6.0-beta3) with harness adapters shared
from `thysalion-test-support` (`crates/test-support/`). Two adapters live
there, deliberately the same shape:

- `BevyHarness` builds a `MinimalPlugins` app with `HarnessCorePlugin` and
  hands it to steps via the reserved `rstest_bdd_harness_context` fixture. It
  sits behind the crate's non-default `bevy` feature, which is what keeps
  `thysalion-world` — which dev-depends on this crate — free of `bevy` until
  ADR 005 stages that dependency in at roadmap 2.1.1.
- `LoaderHarness` hands steps a `LoaderSession`: a plain struct wrapping a
  scene source, a selected document, and the outcome of the last load. It is on
  the default-feature path, so a suite that only loads scenes pays for no
  engine.

`LoaderSession::document`, `load`, and `load_other` return `Result` for missing
document selection or encoding-operation failures. BDD steps should propagate
those errors, adding context when useful. Scene-load success or failure is
recorded separately in `outcome` for assertions. Use `loaded()` for successful
loads and `diagnostics()` for validation failures; their Rustdoc documents each
accessor's preconditions.

`crates/test-support/src/scenes.rs` is the single statement of where the
committed fixture scenes live and the single place that takes ambient
filesystem authority to reach them; every suite that reads a fixture goes
through it.

A helper belongs in `thysalion-test-support` when two or more test targets need
it and it drives public crate surface. A helper one suite uses stays in that
suite's `tests/` tree. Plane crates take the crate as a *dev*-dependency only:
the dev-dependency loop with `thysalion-world` is the `serde`/`serde_test`
shape and is legal to Cargo, but a normal-edge cycle is not.

Feature files live beside their suites — `crates/harness/tests/features/`,
`crates/world/tests/features/`, and `crates/test-support/tests/features/`, the
last of which hosts the combined scenario that builds a headless app, loads a
fixture scene into it, and asserts against the harness's registered
diagnostics. Unit-level mathematics uses plain `rstest`; generated-input
properties (zoom clamping, the rig's action-sequence model) use `proptest`; and
compile-time contracts (for example, struct-literal construction of
`#[non_exhaustive]` harness types being rejected) are pinned with `trybuild`
cases under `crates/harness/tests/ui/` and `crates/test-support/tests/ui/`. The
latter also covers replay errors and the Bevy feature gate.

The windowed half is behaviourally tested too, without a window or graphics
device: `crates/harness/src/windowed_tests.rs` runs `DemoHarnessPlugin` under
`MinimalPlugins`, where camera and UI text components are plain entity data.
The module documents its isolation seams (the `OverlayTimer` brink seam and the
plugin-owned screenshot `CaptureSequence` resource).

The windowed modules (camera, overlay, screenshot) and demo binaries cannot
execute in continuous integration; they carry `#[coverage(off)]` and the
Makefile's coverage target mirrors the same boundary with an ignore pattern. Do
not count new windowed code against the coverage ratchet — keep logic testable
headless and leave only thin windowed shims excluded.

### The replay envelope

`thysalion_test_support::replay` carries the deterministic replay session
format of design §14 (invariant I1): a versioned `SessionHeader` followed by
tick-stamped `TickRecord`s. The payload type `InputRecord` is uninhabited until
roadmap step 4.1.2 defines the circuit boundary, so no input values are
recorded yet. Session documents can still contain tick records with empty input
lists. [ADR 008](adrs/adr-0008-replay-record-format.md) owns the rules; the
short version is that the format copies ADR 006's canonical-encoding discipline
wholesale.

The empty-session byte-identity criterion has checked-in golden bytes under
`crates/test-support/tests/fixtures/golden/` and is asserted by
`an_empty_session_round_trips_byte_identically`. Separately,
`a_populated_session_round_trips_byte_identically` records and replays ticks 3
and 11, each with an empty input list. Both tests check record/replay/re-record
byte identity within one build. Refresh the golden bytes only deliberately — a
change there is a wire-format change and needs a `FormatVersion` bump and an
ADR 008 version-history entry:

```console
$ cargo test -p thysalion-test-support --test replay_round_trip -- \
    --ignored regenerate
```

Screenshots (`F12`, on key release) save to
`screenshots/<slug>-<timestamp>-<sequence>.png` (git-ignored). Bevy screenshots
can lag the camera by one frame (bevyengine/bevy issue 18230); let the view
settle before capturing.

## Scene fixtures

Fixtures live in two places: layered-text sources under
`assets/scenes/src/<name>/`, and their compiled output in `assets/scenes/`
(`*.scene.json`, `*.provenance.json` sidecars, and `assets/scenes/knowledge/`
TriG sources). The compiled documents are committed build artefacts,
deliberately: a contributor with no `uv` must still be able to build, test, and
run the demos. The authoring sources are the review surface; the compiled JSON
is not. The format itself is decided in
[ADR 006](adrs/adr-0006-scene-document-model.md) and referenced in full in
[World plane architecture](world-plane-architecture.md).

### The authoring format

`scene.toml` declares the scene's dimensions, chunk size, palette, lighting,
entities, and knowledge, plus `content_origin` and `content_extent` — the
sub-box the layer rasters cover inside the declared extent. `legend.toml` maps
one character to one palette name. `layers/z###.txt` supplies one text raster
per populated layer; an absent layer is air, and the files present need not be
contiguous.

### Raster rules

- A raster covers the content sub-box only, never the declared extent.
- Row 0 is `content_origin.y`, column 0 is `content_origin.x`, and `y`
  increases downward as the file reads — this is how a layer looks viewed from
  above.
- `z<nnn>.txt` supplies the layer at `content_origin.z + nnn`.
- Every character in a raster must appear in `legend.toml`; an unlisted
  character is an error, never a silent air.
- A short row is an error rather than being padded: padding would hide a
  truncated edit.
- Trailing whitespace is stripped before a row is measured.

### Human units

`scene.toml` accepts human units where the compiled document stores integers:
`azimuth = "17.45deg"` compiles to `1745` centi-degrees, and
`probe_spacing = "2m"` compiles to `2000` millimetres.

### A worked example: `bare-cell`

`assets/scenes/src/bare-cell/` is the smallest fixture: a 32 x 32 x 32 scene
with a 4 x 4 x 2 content box at the origin. Its `legend.toml` maps `.` to air
and `#` to `stone-block`:

```toml
"." = "air"
"#" = "stone-block"
```

`layers/z000.txt`, the layer at `content_origin.z + 0`, is a solid stone floor:

```text
####
####
####
####
```

`layers/z001.txt`, the layer at `content_origin.z + 1`, leaves a stone post at
each corner and air between them — not a ring, which would need its edges
filled. This is the raster `assets/scenes/src/bare-cell/layers/z001.txt`
actually holds, so the two cannot drift:

```text
#..#
....
....
#..#
```

### Regenerating the schema

Run `make schema` after changing the scene document. Review the diff as a
change to what editors accept, including required fields, ranges and version
compatibility. Never patch the generated file by hand. Run `make schema-check`
to compare bytes and `make schema-validate` to check the four shipped scenes
with an independent validator.

To add a corrupt fixture, copy a valid small scene into the corrupt fixture
directory and introduce one fault. Register its expected loader diagnostic in
`crates/world/tests/support/corrupt_classes.rs`. Check the loader report and
the structural path snapshot against the intended fault before accepting
changes. Use `googletest` for matchers, `pretty_assertions` for readable
equality diffs and `insta` for stable diagnostic contracts.

### Bumping `schemars` or `jsonschema`

Update the exact pin and lockfile, then run `make schema` and `make test`.
Confirm the O5 differential sweep still classifies 1,822 edits as 354 accepted,
1,187 malformed, 91 local failures and 190 semantic failures. Investigate any
shift before accepting snapshot changes. Check the generated diff and run both
schema checks above.

### Bumping the document version

1. For a minor bump, add the field with `#[serde(default)]`.
2. Bump `SUPPORTED_VERSION` in the world document module.
3. Update `DOCUMENT_VERSION` in `scripts/build_fixture_scenes.py` and run
   `make scenes`.
4. Update `SCENE_SCHEMA_VERSION` in the Makefile.
5. Run `make schema` to write the new version's file.
6. Add the previous file's BLAKE3 hash to `FROZEN_SCHEMAS` in
   `crates/world/tests/schema_artefact.rs`.
7. Record the change in Table 6 of the
   [world architecture](world-plane-architecture.md#version-history).
8. Review and deliberately refresh the golden bytes, then run `make all`.

### Regenerating fixtures

`make scenes` compiles the sources into `assets/scenes/`. `make scenes-check`
regenerates into a temporary directory and compares byte for byte, so a
hand-edited fixture or a stale generator run cannot go unnoticed.
`make scripts-test` runs the generator's own pytest suite under
`scripts/tests/`. All three are wired into `make all`.

### Checking a scene document

`crates/world/examples/scene-check.rs` is a deliberately thin wrapper over
`thysalion_world::check`:

```sh
cargo run -p thysalion-world --example scene-check -- \
    assets/scenes/keep-interior.scene.json
```

It exits `0` for a valid scene, `1` when the document is wrong (it failed
validation, or it failed to parse), `2` when the document or one of its
resources could not be read, and `64` for a command-line usage error — a
contributor scripting against the tool needs those codes to hand. See "Reading
a diagnostic report" in [World plane architecture](world-plane-architecture.md)
for how to read the tool's output.

## Binary assets and Git LFS

The repository stores binary reference assets — currently the concept art in
`references/` — as [Git LFS](https://git-lfs.com/) attachments, tracked by the
`references/*.png` rule in `.gitattributes`. Install `git-lfs` and run
`git lfs install` before cloning (or run `git lfs pull` after a clone made
without it); otherwise the tracked files check out as small text pointer stubs
rather than images.

The tracking pattern is case-sensitive: `references/*.png` does not match
uppercase `.PNG` files. Add a matching rule before accepting uppercase
reference assets, or rename them to the lowercase extension.

When adding a new binary asset type, add a matching `git lfs track` rule to
`.gitattributes` in the same commit as the first asset, and confirm the staged
file is a pointer with `git lfs ls-files` before pushing.

## Spelling policy

Prose uses en-GB-oxendict spelling enforced by the shared
`typos-config-builder` gate. Run `make spelling`. The gate regenerates the
tracked `typos.toml` on every run from the live estate-wide shared dictionary
and the narrow repository overlay in `typos.local.toml`, then checks the
maintained prose. Because the dictionary is live, a word added to the shared
dictionary needs no change here and `typos.toml` must never be drift checked in
continuous integration.

`TYPOS_CONFIG_BUILDER_VERSION` in the `Makefile` pins the
`typos-config-builder` release the gate runs (currently `v0.1.3`). Raise it
together with the regenerated `typos.toml`, never on its own. The builder
requires Python 3.14 or newer, so the target passes `--python 3.14` and `uv`
fetches that interpreter when the host lacks one.

Inline code spans are checked. Fenced blocks are ignored, but a term inside
single backticks is read like any other word, so an identifier, a file name or
a deliberately US spelling quoted in the prose will be flagged. Record it under
`[patterns]` in `typos.local.toml` and **include the backticks in the
pattern**: scoping the exception to the quoted form keeps the same letters
corrected when they appear in prose. Never widen the pattern back to all inline
code, and never add the bare word under `[words] accepted`, which disables the
correction across the whole repository.

Hand-editing `typos.toml` is not supported; any edits are overwritten on the
next run.

### Security audit ignores

Security audit jobs may set `CARGO_AUDIT_IGNORES` for narrowly scoped RustSec
advisories that affect unused or tooling-only dependency paths. Keep each
ignore tied to a documented runtime impact analysis, and remove it when the
affected dependency leaves the graph or the project starts using the advised
runtime path.

## Workflow pins and Dependabot

Dependabot owns the upgrade of GitHub Actions and reusable workflows, including
calls into `leynos/shared-actions`. Contract tests that assert a caller's exact
commit SHA create a lockstep dependency: every time Dependabot opens a bump PR,
the test fails until a human edits the pinned constant to match. That defeats
the purpose of automated dependency updates and turns a routine bump into a
manual chore.

Contract tests may still verify the *shape* of a reusable-workflow caller. They
must not verify the specific SHA value.

- Do assert the workflow references the correct reusable workflow path.
- Do assert the ref is pinned to a full 40-character commit SHA, not a
  mutable branch such as `main` or `rolling`.
- Do assert the expected `on:` triggers, least-privilege `permissions:`, and
  the inputs the caller relies on.
- Do not hard-code the current SHA value as an expected string. Match it with
  a pattern instead.
- Do not fail a test purely because Dependabot bumped the pinned SHA.

```python
import re

SHA_RE = re.compile(r"^[0-9a-f]{40}$")

def test_uses_pinned_full_sha(caller_step):
    ref = caller_step["uses"].split("@")[-1]
    assert SHA_RE.match(ref), f"expected a 40-hex commit SHA, got {ref!r}"
```

If a workflow's behaviour genuinely depends on a feature only present from a
particular commit onwards, express that as a comment or a changelog note, not
as a test assertion on the SHA string.

[netsuke-policy]: https://github.com/leynos/netsuke/blob/924cb215d3841048dbf6649767a510d2a5dfb1b7/clippy.toml

## YAML lint

`make lint` runs `make yamllint` and `make actionlint` as prerequisites.
`make yamllint` runs `yamllint --strict` over every tracked `.yml` and `.yaml`
file, reading `.yamllint.yml`, which extends the estate base
`.yamllint-estate.yml` (a verbatim copy of the estate canon; do not edit it).
The base ignores Helm chart templates (`**/charts/**/templates/`), so a tracked
file there is passed to yamllint but not checked, and a local `ignore` in
`.yamllint.yml` replaces that entry rather than adding to it. Run it from the
repository root, because yamllint resolves `extends` against the current
directory. `make actionlint` checks the GitHub Actions workflows, accepting the
runner labels in `.github/actionlint.yaml`, and runs ShellCheck over their Bash
and `sh` `run:` scripts when it is on `PATH` (it skips PowerShell steps).

Install the tools locally at the versions CI uses:
`uv tool install yamllint==1.38.0`, and the `actionlint` 1.7.12 and
`shellcheck` 0.11.0 release binaries (a package manager's builds can differ and
change what the lint reports). CI installs the same pinned versions with the
`install-yaml-lint` action of `leynos/shared-actions` before it runs
`make lint`. The `YAMLLINT` and `ACTIONLINT` variables name the commands when
they are not on `PATH`.
