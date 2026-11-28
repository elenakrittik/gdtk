# AGENTS.md

Rust workspace (`crates/*`). `gdtk` is a Godot toolkit CLI: GDScript/GodotCfg parsers, a linter, and a Godot version manager. The repo is not a Godot project, root `project.godot` is only for testing purposes.

## Toolchain

- Everything requires **nightly Rust**: every crate uses `#![feature(...)]`. There is no `rust-toolchain.toml`; CI pins `nightly-2024-12-01` (duplicated across every workflow — `nightlies.yml` semi-automatically rotates it via PRs). If stable errors on unstable features, you're on the wrong toolchain.
- `rustfmt.toml` sets `unstable_features = true`, so formatting needs nightly rustfmt: `cargo +nightly fmt`.

## Commands (mirror CI)

- Tests: `cargo test --doc` then `cargo nextest run` (nextest is the CI runner). All `#[test]`s are inline `#[cfg(test)]` module tests — there are no integration-test dirs, benches, or dev-dependencies. Focused runs: `cargo test -p <crate>` / `cargo test -p <crate> <name>`.
- Clippy: `cargo clippy` (CI passes no `-D warnings`). `crates/gdtk/src/main.rs` has `#![deny(clippy::disallowed_types)]`; `crates/gdtk-gdscript-parser/clippy.toml` disallows `print/println` macros.
- Unused deps: `cargo shear` must pass (`cargo install cargo-shear`). `gdtk-paths` whitelists `dirs` via `[package.metadata.cargo-shear]`.
- CI order: shear → clippy → rustfmt → tests.

## Layout

- `crates/gdtk` — the only binary. Arg parsing is hand-rolled via the `tapcli` framework (`Command` trait, `crates/tapcli/src/command.rs`), **not clap**. CLI tree: `gdtk godot {list,run,install,uninstall,default}` and `gdtk lint <files|dirs>`; `gdtk dev {gdscript,godotcfg}` exists only under `debug_assertions` or the `dev` feature.
- `cliui` — interactive keyboard prompts; `godot install/run/uninstall/default` and `gdtk run` need a real TTY and don't work headless.
- `gdtk-gdscript-parser` / `gdtk-godotcfg-parser` / `gdtk-gdscript-ast` — parsers + AST. Parser tests live next to each module (`statements.rs`, `expressions.rs`, `match_.rs`, ...); `test_utils.rs` is `#[cfg(test)] pub(crate)`. The lexer also produces the `noqa:CODE` map used by the linter.
- `gdtk-lint` — lint engine; built-in lints under `syntax`, `redundancy`, `style`, `design` (design is empty). Honours `noqa:CODE` comments.
- `gdtk-gvm` — Godot version manager. `build.rs` runs `cynic_codegen` against `schemas/github.graphql`; queries live in `src/queries/`. On Windows the default-version link is a `.lnk` (via `mslnk`), not a symlink.
- `gdtk-span` (`Span = Range<usize>`), `gdtk-paths` (XDG dirs + `dir!` macro), `diagnosis` (feature-gated visualizers; `gdtk` builds it with `codespan-reporting`).

## Gotchas

- `[patch.crates-io]` pins a **fork of `logos`** (elenakrittik/logos) and **unreleased `ureq` 3.x** git revs on purpose — don't bump them casually. The commented `logos = { path = "../logos" }` line is a local-dev hint; leave it.
- No `[workspace.dependencies]` — every crate declares its own deps.
- Root `.gitignore` ignores top-level `*.gd`, `*.godot`, `*.txt`, `*.svg` as "test files" — scratch files at repo root won't appear in `git status`.
- First builds are slow: `cynic-codegen`, the `logos` fork, and `ureq` all compile from source.
