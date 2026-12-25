# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project: Nyxel-launcher (Rust)

### Common commands

- Build:
  - `cargo build`
- Run (uses default data dir next to the executable):
  - `cargo run -- <profile_id> <version_id> <username>`
  - Examples:
    - `cargo run -- default 1.21.4 Alice`
    - `cargo run -- default 1.21.4 "Player Name"`
- Run with a custom data directory:
  - `cargo run -- --data-dir /path/to/dir <profile_id> <version_id> <username>`
- Lint / formatting:
  - `cargo clippy --all-targets -- -D warnings`
  - `cargo fmt --all -- --check`
- Tests:
  - `cargo test` (currently reports 0 tests; the crate is a single binary without unit tests)

### How to pass arguments

Argument parsing happens in `ensure_default_config`:
- `--data-dir <path>` sets the persistent root directory.
- Remaining positional args are interpreted as:
  1) `profile_id` (defaults to `launcher.json`’s `active_profile`)
  2) `version_id` (overrides the chosen profile’s `profile.json` version)
  3) `username` (overrides the chosen profile’s `profile.json` username)

Code pointers:
- `ensure_default_config`: `src/main.rs:208-269`

### Runtime layout (what the launcher writes)

The persistent root dir is resolved by `resolve_root_dir`:
- default: `Nyxel-launcher-data` in the same directory as the built binary (`current_exe()` parent)
- override: `--data-dir <path>`

Code pointer: `resolve_root_dir`: `src/main.rs:191-206`

Under that root, the launcher creates/uses:
- `launcher.json` (global config): `active_profile`, `default_ram_mb`, `java_bin`
- `profiles/<profile_id>/profile.json` (per-profile config): `name`, `version`, `username`, `ram_mb?`, `extra_jvm_args[]`
- `shared/`
  - `versions/<version_id>/<version_id>.json` (downloaded version manifest JSON)
  - `versions/<version_id>/client.jar`
  - `libraries/` (downloaded library artifacts)
  - `assets/` (used only for path placeholders passed to the game; this launcher doesn’t download the asset index/data itself)
- `profiles/<profile_id>/`
  - `game/` (set as the working directory for the Java process)
  - `natives/` (extracted native files from classifier JARs)

### High-level architecture / execution flow

This repo is essentially a single entrypoint binary (`src/main.rs`). There are no modules; the “architecture” is the staged pipeline implemented in `main`.

1) Config + directories
- Resolve root dir (`resolve_root_dir`) and ensure `launcher.json` + `profile.json` exist.
- Compute an offline-mode UUID from `username` via `offline_uuid`.

Code pointers:
- `offline_uuid`: `src/main.rs:121-134`
- `main` starts at `src/main.rs:309`

2) Fetch Mojang version metadata
- Downloads the global version manifest (`MANIFEST_URL`) and selects the `versions[]` entry whose `id` matches the configured `profile.json` version.
- Downloads that version’s JSON.

Code pointers:
- `MANIFEST_URL`: `src/main.rs:7`
- Version manifest selection + download: `src/main.rs:340-360`

3) Download libraries + extract natives
- Iterates over `libraries` from the version JSON.
- Filters libraries by OS/arch rules (`library_allowed_on_current_os`).
- Downloads:
  - `downloads.artifact` (regular jars)
  - `downloads.classifiers` for native candidates matching the current OS (`classifier_matches_current_os`), then extracts entries from the JAR into `profiles/<profile_id>/natives`.

Code pointers:
- `library_allowed_on_current_os`: `src/main.rs:136-167`
- `classifier_matches_current_os`: `src/main.rs:169-178`
- Download + native extraction loop: `src/main.rs:365-404`
- `extract_natives`: `src/main.rs:288-307`

4) Build the Java classpath and game arguments
- Classpath = all downloaded library jars + `client.jar`.
- Chooses game args either from `arguments.minecraftArguments` (legacy) or `arguments.game` (modern form).
- Replaces Mojang placeholders (e.g. `${auth_player_name}`, `${version_name}`, `${game_directory}`, `${assets_root}`, etc.) using the `replacements` table.

Code pointers:
- Game args parsing: `src/main.rs:414-424`
- Placeholder replacements + substitution: `src/main.rs:425-446`

5) Spawn Java
- Uses `java_bin` + `-Xmx<ram_mb>M` + `-Djava.library.path=<natives_dir>`.
- Sets working directory to `game_dir`.
- Runs `ver.main_class` with the resolved args.

Code pointers:
- JVM start + command assembly: `src/main.rs:447-469`

### Notes that matter for debugging

- OS/arch native selection is intentionally conservative:
  - Linux: requires `natives-linux` and excludes `arm` (`classifier_matches_current_os`)
  - Windows/macOS logic depends on the `current_os_name()` and classifier key patterns

Code pointers:
- `current_os_name`: `src/main.rs:95-103`
- `classifier_matches_current_os`: `src/main.rs:169-178`

- Library rules evaluation is driven by `rules[].action == "allow"` and `rules[].os` (name/arch) matching.

Code pointer: `src/main.rs:136-167`

- There are currently no unit/integration tests; runtime behavior is the primary validation path.

## External config import (optional)

I found user-level Codex/Gemini-related files under your home directory (e.g. `~/.codex/`). If you want Claude Code to import what it can (MCP servers, slash commands, available skills/subagents, and instruction snippets), reply with `/import`.

If `/import` isn’t available on this surface, run `claude import` from a terminal instead and tell me what it reports so I can incorporate the useful bits into this workflow.
