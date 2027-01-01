#![forbid(unsafe_code)]
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let prog = std::env::args()
        .next()
        .unwrap_or_else(|| "annotate-output".into());
    ExitCode::from(sigmaos_annotate_output::run(&args, &prog) as u8)
}
