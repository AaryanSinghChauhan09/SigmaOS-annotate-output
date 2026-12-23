# AGENTS.md — SigmaOS-annotate-output

## Build & Test

```sh
cargo build
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

## Rules

- No unsafe code (`#![forbid(unsafe_code)]`).
- No hardcoded secrets — env vars or secret manager only.
- GPL-3.0-or-later. SigmaOS identity only; no upstream project references.
- Single `main` branch; tests follow AAA pattern.
- Component manifest: `COMPONENT.toml`. Interconnect: `tools-sigmaos.sh`.
- NO DEMO & NO STUB — real working code only.
- Fidelity target: byte-identical observable behaviour vs the reference
  tool where applicable.

## Component notes

- `annotate-output`-compatible stream annotator: prefixes stdout lines
  with `O:`, stderr lines with `E:`, and informational lines
  (`Started`/`Finished with exitcode N`) with `I:`, each preceded by a
  `+FORMAT` timestamp (strftime, or literal when no `%` appears).
- The annotated command is executed through a `dash` wrapper script
  (83 filler lines + `"$@"` at line 84) so dash builtin semantics
  (format-reuse `printf`, `echo` backslash escapes, `: 84:` error
  line numbers) match the reference shell script exactly.
- Quirk fidelity: `exec`/`exit`/`return` (and erroring special
  builtins) terminate the wrapper subshell early, breaking the
  exit-code protocol — emulated by reporting `exitcode 2` with a raw
  `Illegal number:` stderr line, matching the reference.

## Repository Skill

- Read `.agents/skills/sigmaos-annotate-output-maintenance/SKILL.md` before changing code, tests, manifests, or documentation.
- Also load `~/.agents/skills/sigmaos-universal-component-maintenance/SKILL.md` (universal rules for all SigmaOS repos).
- Also load `~/.agents/skills/sigmaos-engineering-principles-extended/SKILL.md` (domain-specific rules).
- Also load `.agents/skills/sigmaos-debian-mint-parity/SKILL.md`, `.agents/skills/sigmaos-testing-and-verification/SKILL.md`, and `.agents/skills/sigmaos-docs-wiki-and-security/SKILL.md`.
