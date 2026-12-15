# SigmaOS-annotate-output

annotate-output-compatible stream annotator — runs a command and
prefixes each stdout line with `O:`, each stderr line with `E:`, and
emits `Started`/`Finished with exitcode N` informational lines, all
tagged with a `+FORMAT` timestamp.

- **Category:** system / developer tooling
- **Language:** Rust
- **Provides:** `annotate-output`

Part of the [SigmaOS](https://github.com/AaryanSinghChauhan09/SigmaOS)
multi-repository component ecosystem.

## Behaviour

```
annotate-output [+FORMAT] command [args...]
```

- `+FORMAT`: timestamp format passed to `date +FORMAT`; if it contains
  no `%`, the whole string is used literally (one `%` is stripped).
- Lines without a trailing newline are emitted without one.
- `Finished with exitcode N` reports the wrapped command's exit status.
- Special-builtin failures (`exec`, `exit`, `return`, erroring
  `local`/`set`/etc.) reproduce the reference's pipeline-break quirk:
  `Finished with exitcode 2` plus a raw shell error on stderr.

## Development

```sh
cargo build
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```
