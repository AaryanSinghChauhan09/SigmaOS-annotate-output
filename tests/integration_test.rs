use std::process::{Command, Stdio};

fn annotate(args: &[&str]) -> (Vec<u8>, Vec<u8>, i32) {
    let out = Command::new(env!("CARGO_BIN_EXE_annotate-output"))
        .args(args)
        .stdin(Stdio::null())
        .output()
        .expect("spawn annotate-output");
    (out.stdout, out.stderr, out.status.code().unwrap_or(-1))
}

#[test]
fn help_prints_usage() {
    // Arrange / Act
    let (out, _err, code) = annotate(&["--help"]);
    // Assert
    assert_eq!(code, 0);
    let text = String::from_utf8_lossy(&out);
    assert!(text.contains("Usage: annotate-output"));
    assert!(text.contains("+FORMAT"));
}

#[test]
fn no_args_prints_usage_and_exits_1() {
    // Arrange / Act
    let (out, _err, code) = annotate(&[]);
    // Assert
    assert_eq!(code, 1);
    assert!(String::from_utf8_lossy(&out).contains("Usage:"));
}

#[test]
fn literal_format_prefixes_lines() {
    // Arrange / Act — +FOO is a literal timestamp (no %)
    let (out, _err, code) = annotate(&["+FOO", "printf", "hello\\nworld\\n"]);
    // Assert
    assert_eq!(code, 0);
    let text = String::from_utf8_lossy(&out);
    // dash echo expands \n in the Started line into real newlines
    assert!(text.contains("FOO I: Started printf hello"));
    assert!(text.contains("FOO I: world"));
    assert!(text.contains("FOO O: hello"));
    assert!(text.contains("FOO O: world"));
    assert!(text.contains("FOO I: Finished with exitcode 0"));
}

#[test]
fn program_exit_status_is_propagated() {
    // Arrange / Act
    let (_out, _err, code) = annotate(&["+FOO", "sh", "-c", "exit 3"]);
    // Assert
    assert_eq!(code, 3);
}

#[test]
fn missing_program_exits_127() {
    // Arrange / Act
    let (out, _err, code) = annotate(&["+FOO", "definitely-not-a-real-program-xyz"]);
    // Assert
    assert_eq!(code, 127);
    let text = String::from_utf8_lossy(&out);
    assert!(text.contains("Finished with exitcode 127"));
    assert!(text.contains("not found"));
}

#[test]
fn stderr_lines_get_e_marker() {
    // Arrange / Act
    let (out, _err, code) = annotate(&["+FOO", "sh", "-c", "echo oops >&2"]);
    // Assert
    assert_eq!(code, 0);
    let text = String::from_utf8_lossy(&out);
    assert!(text.contains("FOO E: oops"));
}

#[test]
fn missing_trailing_newline_is_preserved() {
    // Arrange / Act — printf without trailing newline
    let (out, _err, code) = annotate(&["+FOO", "printf", "partial"]);
    // Assert
    assert_eq!(code, 0);
    let text = String::from_utf8_lossy(&out);
    // The partial O line has no newline, so Finished follows on same line
    assert!(text.contains("FOO O: partialFOO I: Finished"));
}

#[test]
fn dash_echo_escapes_in_started_line() {
    // Arrange / Act — arg contains a literal \n which dash echo expands
    let (out, _err, code) = annotate(&["+FOO", "printf", "a\\nb"]);
    // Assert — Started line is split into two annotated lines
    assert_eq!(code, 0);
    let text = String::from_utf8_lossy(&out);
    assert!(text.contains("FOO I: Started printf a"));
    assert!(text.contains("FOO I: b"));
}

#[test]
fn exec_builtin_breaks_exit_protocol() {
    // Arrange / Act — `exec` terminates the reference's pipeline subshell
    let (out, err, code) = annotate(&["+FOO", "exec", "true"]);
    // Assert — quirk: exitcode 2, raw Illegal number on stderr
    assert_eq!(code, 2);
    let text = String::from_utf8_lossy(&out);
    assert!(text.contains("Finished with exitcode 2"));
    let etext = String::from_utf8_lossy(&err);
    assert!(etext.contains("exit: Illegal number:"));
}

#[test]
fn special_builtin_error_breaks_protocol() {
    // Arrange / Act — `local` outside a function errors and exits the shell
    let (out, err, code) = annotate(&["+FOO", "local", "Y=1"]);
    // Assert
    assert_eq!(code, 2);
    let text = String::from_utf8_lossy(&out);
    assert!(text.contains("Finished with exitcode 2"));
    let etext = String::from_utf8_lossy(&err);
    assert!(etext.contains("exit: Illegal number:"));
}

#[test]
fn builtin_errors_report_line_84() {
    // Arrange / Act — dash reports the wrapper's `"$@"` line (84)
    let (out, _err, code) = annotate(&["+FOO", "getopts"]);
    // Assert
    assert_eq!(code, 2);
    let text = String::from_utf8_lossy(&out);
    assert!(text.contains(": 84: getopts:"));
}
