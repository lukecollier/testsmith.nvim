# Agent Guide

This file is for ChatGPT/Codex agents working in this repository. Keep it high signal: read this first, then inspect only the files relevant to the requested change.

## Project Snapshot

Testsmith is a Rust CLI plus Neovim plugin that finds or creates test files.

- Rust crate: `testsmith-nvim`
- CLI entrypoint: `src/main.rs`
- Library/FFI entrypoint: `src/lib.rs`, `src/ffi.rs`
- Neovim plugin: `lua/testsmith/init.lua`
- Lua FFI loader: `lua/testsmith/ffi.lua`
- Plugin autoload entry: `plugin/testsmith.lua`
- Built distribution libraries: `lib/{platform}/`

The core Rust flow is:

1. Parse CLI options in `src/cli.rs`.
2. Detect language/framework/structure in `src/config/`.
3. Resolve the target test path using `src/resolver/`.
4. Generate boilerplate using `src/template/`.
5. Orchestrate creation/navigation in `src/generator.rs`.

## Fast Context Map

- Add or change CLI flags/enums: `src/cli.rs`
- Change source-to-test path rules: `src/resolver/`
- Change generated test content: `src/template/`
- Register a new template: `src/template/registry.rs`
- Change language/framework validation: `src/config/language.rs`, `src/config/framework.rs`
- Change auto-detection: `src/config/framework_detector.rs`, `src/config/structure_detector.rs`, `src/config/project_root.rs`
- Change Neovim behavior, commands, keymaps, fallback logic: `lua/testsmith/init.lua`
- Change native LuaJIT FFI boundary: `src/ffi.rs` and `lua/testsmith/ffi.lua`
- Change build/distribution behavior: `Makefile`, `scripts/`, `docs/DEVELOPMENT.md`

## Development Commands

Prefer these before searching the repo for alternatives:

```bash
cargo test
cargo check
cargo fmt --check
cargo build --release
```

Use `cargo build --release` when testing Neovim FFI behavior. The Lua loader prefers system libraries, then `target/release/`, then bundled `lib/`, then falls back to the CLI.

## Extension Pattern

When adding a language or framework, update the full path, not just the visible enum:

- Add enum values in `src/cli.rs`.
- Add language detection/default framework in `src/config/language.rs`.
- Add validation in `src/config/framework.rs`.
- Add framework detection if project config can reveal it.
- Add or reuse a resolver in `src/resolver/`.
- Add a template in `src/template/`.
- Register it in `src/template/registry.rs`.
- Add unit tests near the changed module.
- Verify the CLI path and, if relevant, the Lua plugin path.

## Testing Style

Most Rust tests are inline `#[cfg(test)]` module tests. Prefer focused unit tests beside the code being changed. The Rust side uses `FileSystem::new_memory()` where possible, so avoid real filesystem tests unless the feature specifically needs project config files or platform paths.

For Lua-facing changes, check both FFI-preferred and CLI fallback behavior. Avoid assuming FFI is available in user environments.

## Agent Operating Rules

- Do not touch unrelated dirty files. Check `git status --short` before edits.
- Preserve existing module boundaries and naming conventions.
- Keep changes small and behavior-driven; this repo favors simple traits and registries over large abstractions.
- Use `rg`/`rg --files` for search.
- Prefer local docs before broad search: `README.md`, `docs/DEVELOPMENT.md`, `docs/TESTING_WORKFLOW.md`, and this file.
- Do not edit generated/bundled libraries in `lib/` unless the request is explicitly about distribution artifacts.
- If a change affects both Rust and Lua behavior, update both sides in the same pass or call out the gap.
- For ChatGPT/Codex sessions, start by reading this file, `Cargo.toml`, and only the targeted modules from the Fast Context Map.

