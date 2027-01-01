.PHONY: help all clean fetch test build release coverage lint lint-clippy lint-whitaker \
	typecheck fmt check-fmt markdownlint spelling nixie audit rust-audit demo \
	schema schema-check schema-validate scenes scenes-check scripts-test install-build-tools check-build-tools \
	install-markdownlint test-workflow-contracts

SHELL := bash
.NOTPARALLEL: lint


TARGET ?= thysalion

CARGO ?= cargo
RUSTC ?= rustc
BUILD_TOOLS_PREFIX ?= $(HOME)/.local
MOLD_VERSION_FILE ?= tools/mold/VERSION
MOLD_SHA256SUMS_FILE ?= tools/mold/SHA256SUMS
export BUILD_TOOLS_PREFIX MOLD_VERSION_FILE MOLD_SHA256SUMS_FILE
export PATH := $(BUILD_TOOLS_PREFIX)/bin:$(PATH)
BUILD_JOBS ?=
RUST_FLAGS ?=
RUST_FLAGS := -D warnings $(RUST_FLAGS)
# The build standard: every `rustflags` source in `.cargo/config.toml` carries
# the parallel frontend, and the Linux source adds mold. Assigning `RUSTFLAGS`
# replaces those sources outright, so the gate targets restate the flags here.
# Coverage and release builds deliberately take neither.
STANDARD_THREADS_FLAG ?= -Zthreads=8
STANDARD_MOLD_FLAG ?= -Clink-arg=-fuse-ld=mold
BUILD_HOST_OS := $(shell uname -s)
STANDARD_RUSTFLAGS = $(STANDARD_THREADS_FLAG)$(if $(filter Linux,$(BUILD_HOST_OS)), $(STANDARD_MOLD_FLAG))
# Keep inherited backend selectors out of each built-in Cargo profile. Test
# inherits dev and bench inherits release, but either may be overridden by an
# exported profile setting; build scripts and proc macros use build-override.
BACKEND_PROFILE_ENV_UNSETS = \
	-u CARGO_PROFILE_DEV_CODEGEN_BACKEND \
	-u CARGO_PROFILE_DEV_BUILD_OVERRIDE_CODEGEN_BACKEND \
	-u CARGO_PROFILE_TEST_CODEGEN_BACKEND \
	-u CARGO_PROFILE_TEST_BUILD_OVERRIDE_CODEGEN_BACKEND \
	-u CARGO_PROFILE_RELEASE_CODEGEN_BACKEND \
	-u CARGO_PROFILE_RELEASE_BUILD_OVERRIDE_CODEGEN_BACKEND \
	-u CARGO_PROFILE_BENCH_CODEGEN_BACKEND \
	-u CARGO_PROFILE_BENCH_BUILD_OVERRIDE_CODEGEN_BACKEND
# Development builds take the repository's backend (LLVM, the default, unless
# `.cargo/config.toml` opts into Cranelift) and ignore any backend a caller
# exports through their shell environment.
DEVELOPMENT_CARGO_ENV = env -u CARGO_ENCODED_RUSTFLAGS $(BACKEND_PROFILE_ENV_UNSETS) -u CARGO_UNSTABLE_CODEGEN_BACKEND
# Release builds take neither development flag, and keep LLVM, the estate
# standard. They run on the nightly pinned in `rust-toolchain.toml`, like every build.
RELEASE_RUSTFLAGS = env -u CARGO_ENCODED_RUSTFLAGS $(BACKEND_PROFILE_ENV_UNSETS) -u CARGO_UNSTABLE_CODEGEN_BACKEND RUSTFLAGS=""
RUSTDOC_FLAGS ?= --cfg docsrs -D warnings
# --workspace is load-bearing: with a root package present, Cargo would
# otherwise default to the root package alone and silently skip members.
CARGO_FLAGS ?= --workspace --all-targets --all-features
DEMO ?= empty
# Windowed harness modules and demo binaries cannot execute in CI, so they
# are excluded from coverage measurement (see docs/adr-005 and the
# developers' guide "Demo harness" section for the boundary).
COVERAGE_IGNORE ?= --ignore-filename-regex 'crates/(demos|harness/src/(overlay|screenshot|camera))'
CLIPPY_FLAGS ?= $(CARGO_FLAGS) -- $(RUST_FLAGS)
TEST_FLAGS ?= $(CARGO_FLAGS)
TEST_CMD := $(if $(shell $(CARGO) nextest --version 2>/dev/null),nextest run,test)
COVERAGE_LINKER_FLAGS ?= -fuse-ld=lld
COVERAGE_RUST_FLAGS ?= $(RUST_FLAGS) -C link-arg=$(COVERAGE_LINKER_FLAGS)
# Coverage explicitly selects LLVM even though it is the development default,
# so inherited backend overrides cannot change the instrumentation route.
# `COVERAGE_RUST_FLAGS` displaces the development mold flag, because RUSTFLAGS
# replaces Cargo's configured target flags wholesale. The coverage linker is
# lld; a host with a different supported toolchain may override these values.
COVERAGE_CODEGEN_BACKEND ?= llvm
# `-fuse-ld=lld` needs an `ld.lld` on PATH, which a host may not have even
# with clang installed. The rustup toolchain always ships one, so fall back to
# it rather than requiring a system lld just to run the gate locally.
COVERAGE_LLD_DIR ?= $(shell $(RUSTC) --print sysroot)/lib/rustlib/$(shell $(RUSTC) -vV | sed -n 's/^host: //p')/bin/gcc-ld
BUN ?= bun
MDLINT ?= markdownlint-cli2
# `make fmt` and `make check-fmt` call mdtablefix directly. `--git` selects the
# Markdown files Git tracks and `--include-untracked` adds the untracked files
# Git does not ignore, so a new document is formatted before it is staged.
# Both modes need mdtablefix 0.6.0 or later; CI pins the version at the
# install-mdtablefix step.
MDTABLEFIX ?= mdtablefix
MDTABLEFIX_SELECT = --git --include-untracked
MDTABLEFIX_RULES = --wrap --renumber --breaks --ellipsis --fences
NIXIE ?= nixie
TYPOS_CONFIG_BUILDER_VERSION ?= v0.1.3
TYPOS_CONFIG_BUILDER = uv tool run --python 3.14 --from \
	"git+https://github.com/leynos/typos-config-builder.git@$(TYPOS_CONFIG_BUILDER_VERSION)" \
	typos-config-builder
SCENE_BUILDER ?= $(UV_GATE) script -- scripts/build_fixture_scenes.py

# Every uv call goes through the vendored helper, which cleans the environment,
# uses the global uv cache, runs offline first and goes online at most once. See
# https://github.com/leynos/shared-actions/tree/main/uv_gate for the contract.
# Called directly: typos-config-builder at a release tag, which the spelling
# baseline requires.
UV_GATE ?= python3 scripts/uv_gate.py
UV ?= uv
# The helper finds uv on PATH, so a caller's UV=/path/to/uv is honoured by putting
# that uv's directory first on PATH for every recipe.
export PATH := $(if $(findstring /,$(UV)),$(patsubst %/,%,$(dir $(UV))):)$(PATH)
# The CV-005 CodeScene contracts live in shared-actions and run from a full
# commit, so a fix is a pin bump. `.github/cv005.toml` holds this repository's
# only parameters.
CV005_CONTRACTS_REF ?= 88977798a5c3bae1549afb99642529488c665276
CV005_CONTRACTS = $(UV_GATE) tool --python 3.13 --from 'git+https://github.com/leynos/shared-actions@$(CV005_CONTRACTS_REF)\#subdirectory=packages/cv005-contracts' -- cv005-contracts

test-workflow-contracts: ## Check the CV-005 CodeScene workflow contracts
	$(CV005_CONTRACTS) check --repository .

build: check-build-tools ## Build debug binary
	$(DEVELOPMENT_CARGO_ENV) RUSTFLAGS="$(RUST_FLAGS) $(STANDARD_RUSTFLAGS)" $(CARGO) build $(BUILD_JOBS) --bin $(TARGET)
release: ## Build release binary with production Cargo routing
	$(RELEASE_RUSTFLAGS) $(CARGO) build $(BUILD_JOBS) --release --bin $(TARGET)

all: ## Perform a comprehensive check of code, sequentially
	+$(MAKE) check-fmt
	+$(MAKE) lint
	+$(MAKE) test
	+$(MAKE) test-workflow-contracts
	+$(MAKE) spelling
	+$(MAKE) scripts-test
	+$(MAKE) scenes-check
	+$(MAKE) schema-check

clean: ## Remove build artifacts
	$(CARGO) clean
	rm -f .typos-oxendict-base.json .typos-oxendict-base.toml

# The workspace harness enables Bevy through its dev dependency. A separate
# package-only command checks that the default-feature API hides BevyHarness.
fetch: ## Download the locked dependencies once, so nested cargo runs offline
	$(CARGO) fetch --locked --target "$${CARGO_BUILD_TARGET:-host-tuple}"

test: check-build-tools fetch ## Run tests with warnings treated as errors
	# Pay for the nested builds before the timed run: build the test binaries
	# under the run's own flags, then run the three trybuild binaries once, because
	# a plain `--no-run` leaves trybuild's own build tree (the Bevy graph) empty.
	# `--workspace --all-features` keeps Cargo's feature unification the same as
	# the run's, which trybuild reads.
	$(DEVELOPMENT_CARGO_ENV) RUSTFLAGS="$(RUST_FLAGS) $(STANDARD_RUSTFLAGS)" $(CARGO) $(TEST_CMD) --no-run $(BUILD_JOBS) $(TEST_FLAGS)
	$(DEVELOPMENT_CARGO_ENV) RUSTFLAGS="$(RUST_FLAGS) $(STANDARD_RUSTFLAGS)" $(CARGO) test --workspace --all-features --test compile_time_contracts --test passability_ui --test compile_fail $(BUILD_JOBS)
	$(DEVELOPMENT_CARGO_ENV) RUSTFLAGS="$(RUST_FLAGS) $(STANDARD_RUSTFLAGS)" $(CARGO) $(TEST_CMD) $(TEST_FLAGS) $(BUILD_JOBS)
	$(DEVELOPMENT_CARGO_ENV) RUSTFLAGS="$(RUST_FLAGS) $(STANDARD_RUSTFLAGS)" $(CARGO) test --doc --workspace --all-features $(BUILD_JOBS)
	$(DEVELOPMENT_CARGO_ENV) RUSTFLAGS="$(RUST_FLAGS) $(STANDARD_RUSTFLAGS)" $(CARGO) test -p thysalion-test-support --no-default-features --test compile_time_contracts bevy_harness_is_hidden_without_feature $(BUILD_JOBS)

coverage: check-build-tools ## Generate lcov coverage with lld for llvm-tools compatibility
	@echo "coverage linker flags: $(COVERAGE_LINKER_FLAGS)"
	env -u CARGO_ENCODED_RUSTFLAGS $(BACKEND_PROFILE_ENV_UNSETS) PATH="$(COVERAGE_LLD_DIR):$$PATH" \
		CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=clang \
		CARGO_UNSTABLE_CODEGEN_BACKEND=true \
		CARGO_PROFILE_DEV_CODEGEN_BACKEND=$(COVERAGE_CODEGEN_BACKEND) \
		CARGO_PROFILE_TEST_CODEGEN_BACKEND=$(COVERAGE_CODEGEN_BACKEND) \
		CARGO_PROFILE_DEV_BUILD_OVERRIDE_CODEGEN_BACKEND=$(COVERAGE_CODEGEN_BACKEND) \
		CARGO_PROFILE_TEST_BUILD_OVERRIDE_CODEGEN_BACKEND=$(COVERAGE_CODEGEN_BACKEND) \
		RUSTFLAGS="$(COVERAGE_RUST_FLAGS)" \
		CFLAGS="$(COVERAGE_LINKER_FLAGS)" \
		LDFLAGS="$(COVERAGE_LINKER_FLAGS)" \
		$(CARGO) llvm-cov --lcov --output-path lcov.info $(COVERAGE_IGNORE) $(TEST_FLAGS)

lint: interrogate lint-clippy lint-whitaker yamllint actionlint ## Run the docstring gate, then the Rust lint gates in order

# Interrogate scans each target recursively, subject to its default exclusions.
INTERROGATE_VERSION ?= 1.7.0
INTERROGATE_TARGETS ?= scripts
# Level 2 prints a MISSED row per undocumented definition, which the
# `interrogate` recipe below looks for: the rounded percentage alone can pass a
# lone gap.
INTERROGATE_FLAGS ?= -vv --fail-under 100
INTERROGATE ?= $(UV_GATE) tool --python 3.14 --from 'interrogate==$(INTERROGATE_VERSION)' -- interrogate

# Interrogate rounds its percentage to one decimal, so `--fail-under 100` alone
# can pass a lone gap. This recipe also fails when `grep` finds a MISSED row in
# the report on standard output. `grep` reads the whole report (no `-q`), so an
# early exit cannot break the pipe under `pipefail`.
.PHONY: interrogate
interrogate: ## Enforce complete Python docstring coverage
	@report="$$($(INTERROGATE) $(INTERROGATE_FLAGS) $(INTERROGATE_TARGETS))"; \
	  status=$$?; \
	  printf '%s\n' "$$report"; \
	  test "$$status" -eq 0 || exit "$$status"; \
	  found=0; \
	  printf '%s\n' "$$report" | grep '| *MISSED *|' >/dev/null || found=$$?; \
	  if test "$$found" -ne 1; then \
	    printf '%s\n' 'interrogate: undocumented definitions remain (or the MISSED check failed); see above' >&2; \
	    exit 1; \
	  fi

lint-clippy: check-build-tools ## Run rustdoc and Clippy with warnings denied
	$(DEVELOPMENT_CARGO_ENV) RUSTFLAGS="$(RUST_FLAGS) $(STANDARD_RUSTFLAGS)" RUSTDOCFLAGS="$(RUSTDOC_FLAGS)" $(CARGO) doc --no-deps --workspace
	$(DEVELOPMENT_CARGO_ENV) RUSTFLAGS="$(RUST_FLAGS) $(STANDARD_RUSTFLAGS)" $(CARGO) clippy $(CLIPPY_FLAGS)

# Make 4.4 serializes these prerequisites even under `make -j lint`. Keep the
# Whitaker leaf independent so it can run without Cargo's other gates. It runs
# under the toolchain its installer manages, so it takes none of the
# development standard: the literal `RUSTFLAGS` displaces the `rustflags`
# tables, the LLVM override keeps it off any Cranelift opt-in,
# and the installer's directory leads `PATH`. An inherited
# `CARGO_ENCODED_RUSTFLAGS` outranks `RUSTFLAGS`, so it is cleared first.
lint-whitaker: ## Run the installer-managed rolling Whitaker suite
	env -u CARGO_ENCODED_RUSTFLAGS $(BACKEND_PROFILE_ENV_UNSETS) PATH="$${XDG_BIN_HOME:-$(HOME)/.local/bin}:$(PATH)" CARGO_UNSTABLE_CODEGEN_BACKEND=true CARGO_PROFILE_DEV_CODEGEN_BACKEND=llvm RUSTFLAGS="-D warnings" whitaker --all -- $(CARGO_FLAGS)

typecheck: check-build-tools ## Type-check without building
	$(DEVELOPMENT_CARGO_ENV) RUSTFLAGS="$(RUST_FLAGS) $(STANDARD_RUSTFLAGS)" $(CARGO) check $(CARGO_FLAGS)

install-build-tools: ## Install the pinned development linker and toolchain
	@scripts/install-build-tools.sh

check-build-tools: ## Check development linker and toolchain prerequisites
	@scripts/check-build-tools.sh

# Supported demos are derived from the demo binaries on disk, so the guard
# below cannot drift from reality. DEMO and the derived list reach the shell
# via the environment, never via make interpolation, so neither can inject
# shell syntax; the guard rejects anything not in the list before Cargo is
# invoked. `$(value DEMO)` captures the caller's raw text without a second
# expansion, so a value like `$$(shell ...)` is inert data rather than a
# Make function call. tests/demo_guard.rs pins this behaviour.
DEMOS := $(patsubst demo-%,%,$(basename $(notdir $(wildcard crates/demos/src/bin/demo-*.rs))))

demo: export DEMO_SLUG = $(value DEMO)
demo: export DEMO_ALLOWED = $(DEMOS)
demo: check-build-tools ## Run a capability demonstration binary (DEMO=empty by default)
	@case " $$DEMO_ALLOWED " in \
		*" $$DEMO_SLUG "*) : ;; \
		*) \
			printf 'DEMO must be one of: %s (got: %s)\n' \
				"$$DEMO_ALLOWED" "$$DEMO_SLUG" >&2; \
			exit 2 ;; \
	esac
	$(DEVELOPMENT_CARGO_ENV) RUSTFLAGS="$(RUST_FLAGS) $(STANDARD_RUSTFLAGS)" $(CARGO) run -p thysalion-demos --features "demo-$$DEMO_SLUG" \
		--bin "demo-$$DEMO_SLUG"

fmt: ## Format Rust and Markdown sources
	$(CARGO) fmt --all
	$(MDTABLEFIX) --in-place $(MDTABLEFIX_SELECT) $(MDTABLEFIX_RULES)
	@unset FORCE_COLOR; $(MDLINT) --fix "**/*.md"

check-fmt: ## Verify formatting
	$(CARGO) fmt --all -- --check
	$(MDTABLEFIX) --check $(MDTABLEFIX_SELECT) $(MDTABLEFIX_RULES)

markdownlint: ## Lint Markdown files
	$(MDLINT) '**/*.md'
	+$(MAKE) spelling

install-markdownlint: ## Install the CI-matched Markdown linter locally
	@if ! command -v "$(BUN)" >/dev/null 2>&1; then \
		printf 'Bun is required; install Bun, then rerun make install-markdownlint.\n' >&2; \
		exit 127; \
	fi
	$(BUN) add --global --exact markdownlint-cli2@0.22.1

spelling: ## Enforce en-GB-oxendict spelling in Markdown prose
	$(TYPOS_CONFIG_BUILDER) gate --repository .

nixie: ## Validate Mermaid diagrams
	$(NIXIE) --no-sandbox

SCENE_SCHEMA_DIR := schemas
SCENE_SCHEMA_VERSION := 1.0
SCENE_SCHEMA := $(SCENE_SCHEMA_DIR)/scene-document-$(SCENE_SCHEMA_VERSION).schema.json
SCENE_SCHEMA_TOOL = $(CARGO) run --quiet -p thysalion-world --example scene-schema --
CHECK_JSONSCHEMA ?= uvx --exclude-newer 2026-09-22 --from check-jsonschema==0.38.0 check-jsonschema

schema: ## Regenerate the published scene document JSON Schema
	$(SCENE_SCHEMA_TOOL) --write $(SCENE_SCHEMA_DIR) \
		--expect-version $(SCENE_SCHEMA_VERSION)

schema-validate: ## Validate fixture scenes against the schema without Cargo
	$(CHECK_JSONSCHEMA) --check-metaschema $(SCENE_SCHEMA_DIR)/*.schema.json
	$(CHECK_JSONSCHEMA) --schemafile $(SCENE_SCHEMA) assets/scenes/*.scene.json

schema-check: ## Verify the published schema is current, then validate
	@set -eo pipefail; binary=$$($(CARGO) build --locked -p thysalion-world --example scene-schema --message-format=json-render-diagnostics | \
		jq -er 'select(.target.name == "scene-schema" and .executable != null) | .executable'); \
		bash scripts/test-scene-schema.sh "$$binary" "$(SCENE_SCHEMA_VERSION)"
	$(SCENE_SCHEMA_TOOL) --check $(SCENE_SCHEMA_DIR) \
		--expect-version $(SCENE_SCHEMA_VERSION)
	+$(MAKE) schema-validate

scenes: ## Compile assets/scenes/src/ into the committed fixture scenes
	$(SCENE_BUILDER)

# Regenerates into a temporary directory and compares. This is what stops a
# hand-edited fixture, or a generator change nobody re-ran, from going
# unnoticed until the authoring sources become decoration.
#
# Not run inside `cargo test`: `make test` is pure Cargo, and a Rust test
# shelling out to `uv run` would break `cargo test --workspace` for any
# contributor without a Python toolchain and would add a subprocess to the
# coverage-measured surface.
scenes-check: ## Verify the committed fixture scenes match their sources
	$(SCENE_BUILDER) --check

scripts-test: ## Run the Python script test suites
	$(UV_GATE) tool --from 'pytest==9.0.2' --with cyclopts -- pytest scripts/tests -q

audit: rust-audit ## Audit dependencies for known vulnerabilities

rust-audit: ## Audit the Rust workspace for known vulnerabilities
	set -eo pipefail; \
	manifest_list=$$(mktemp); \
	trap 'rm -f "$$manifest_list"' EXIT; \
	printf "Audit metadata phase: deriving workspace manifests\n"; \
	$(CARGO) metadata --no-deps --format-version 1 | python3 -c 'import json, sys; metadata = json.load(sys.stdin); members = set(metadata["workspace_members"]); print(metadata["workspace_root"]); [print(package["manifest_path"]) for package in metadata["packages"] if package["id"] in members]' > "$$manifest_list"; \
	workspace_root=$$(sed -n '1p' "$$manifest_list"); \
	audit_flags=(); \
	for advisory in $$CARGO_AUDIT_IGNORES; do \
		audit_flags+=(--ignore "$$advisory"); \
	done; \
	printf "Auditing Rust workspace %s\n" "$$workspace_root"; \
	sed -n '2,$$p' "$$manifest_list" | while IFS= read -r manifest; do \
		manifest_dir=$$(dirname "$$manifest"); \
		printf "Workspace Rust manifest %s\n" "$$manifest_dir/Cargo.toml"; \
	done; \
	printf "Audit execution phase: running cargo audit\n"; \
	printf "Audit failures may indicate RustSec advisories, cargo metadata errors, or documented ignores that need CARGO_AUDIT_IGNORES entries.\n"; \
	(cd "$$workspace_root" && $(CARGO) audit "$${audit_flags[@]}")

help: ## Show available targets
	@grep -E '^[a-zA-Z_-]+:.*?##' $(MAKEFILE_LIST) | \
	awk 'BEGIN {FS=":"; printf "Available targets:\n"} {printf "  %-20s %s\n", $$1, $$2}'

YAMLLINT ?= yamllint
ACTIONLINT ?= actionlint

.PHONY: yamllint actionlint

# yamllint reads `.yamllint.yml`, which extends `.yamllint-estate.yml`, and
# resolves that path against the current directory, so run it from the root.
yamllint: SHELL := bash
yamllint: .SHELLFLAGS := -eo pipefail -c
yamllint: ## Lint every tracked YAML file strictly
	git ls-files -z '*.yml' '*.yaml' | xargs -0 -r $(YAMLLINT) --strict --

actionlint: ## Lint the GitHub Actions workflows (and their shell scripts when ShellCheck is on PATH)
	$(ACTIONLINT)
