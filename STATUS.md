# SigmaOS-annotate-output — Current Working & Connection Status

## Component

- **Name:** SigmaOS-annotate-output
- **Description:** annotate-output-compatible runner that prefixes program stdout/stderr lines with timestamps (devscripts)
- **Manifest:** `COMPONENT.toml`
- **Agent rules:** `AGENTS.md`

## Working status

- Implementation: Rust crate (`src/lib.rs` + `src/main.rs`), real working code — no stubs.
- Verification gates: `cargo build`, `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`.
- Differential verification: 23/23 cases byte-identical (stdout+stderr+exit status) to the reference devscripts `annotate-output`, covering literal/`date` formats, missing-newline passthrough, dash builtin semantics via the line-84 wrapper script, and the special-builtin pipeline-break quirk (`exec`/`exit`/`return`/erroring builtins → `Finished with exitcode 2`).

## Connections

- Contract `provides`: `annotate-output`, `sigmaos-annotate-output`.
- Sibling components: `SigmaOS-debc`, `SigmaOS-debdiff`, `SigmaOS-debsums`.
- Interconnect helper: `tools-sigmaos.sh` (`info|test|build|sync|deps|peers|link|status|check`).

<!-- sigmaos-whats-next:begin -->

## What's next

- **Declared maturity:** `Implemented`
- **Next milestone:** none
- **Test evidence:** cargo test
- Declared next milestone: none
- Harden edge cases, extend differential tests against the reference behavior, and wire the component into the ISO image / dependent suites.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

<!-- sigmaos-whats-next:end -->
