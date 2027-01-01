#![forbid(unsafe_code)]
//! annotate-output — Rust port of the devscripts `annotate-output` shell
//! script. Runs a program and prefixes each stdout/stderr line with a
//! timestamp (or literal format string) plus an `O:`/`E:`/`I:` marker.
//!
//! Reference semantics (POSIX sh script, dash):
//! - Leading `+FORMAT` args set the timestamp format; `-h`/`--help`/`-help`
//!   prints usage; anything else ends option scanning and starts the program.
//! - FORMAT containing `%` is passed to `date(1)` per line; otherwise the
//!   literal text (minus one leading `+`) is printed.
//! - `Started <args>` and `Finished with exitcode N` go through `echo`,
//!   which interprets dash backslash escapes (\n \t \r \v \f \b \a \\ \0NNN
//!   \NNN, \c truncates output and suppresses the newline).
//! - Program stdout is `O`, stderr is `E`, markers `I`; each line is
//!   "TS LABEL: text". A final chunk without a trailing newline gets none.
//! - O and E handlers run concurrently; lines interleave in arrival order.
//! - Program exit status propagates (128+signal for signals).

use std::io::{self, BufRead, BufReader, Read, Write};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::{Arc, Mutex};

const USAGE: &str = "Usage: annotate-output [options] program [args ...]\n  Run program and annotate STDOUT/STDERR with a timestamp.\n\n  Options:\n   +FORMAT    - Controls the timestamp format as per date(1)\n   -h, --help - Show this message\n";

/// dash(1) `echo` builtin escape processing. Returns the output bytes and
/// whether a trailing newline should follow (false when `\c` was seen).
fn dash_echo(input: &str) -> (Vec<u8>, bool) {
    let b = input.as_bytes();
    let mut out = Vec::with_capacity(b.len() + 1);
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\\' && i + 1 < b.len() {
            let n = b[i + 1];
            let simple = match n {
                b'a' => Some(0x07),
                b'b' => Some(0x08),
                b'f' => Some(0x0C),
                b'n' => Some(b'\n'),
                b'r' => Some(b'\r'),
                b't' => Some(b'\t'),
                b'v' => Some(0x0B),
                b'\\' => Some(b'\\'),
                b'c' => return (out, false),
                _ => None,
            };
            if let Some(v) = simple {
                out.push(v);
                i += 2;
                continue;
            }
            if n.is_ascii_digit() {
                // dash echo: \0 takes the '0' then up to 3 more octal
                // digits; \NNN (N in 1-7) takes up to 3 digits total.
                let (mut j, mut val, max_digits) = if n == b'0' {
                    (i + 2, 0u32, 3)
                } else {
                    (i + 1, 0u32, 3)
                };
                let mut digits = 0;
                if n != b'0' {
                    // n itself is the first octal digit
                    val = (n - b'0') as u32;
                    digits = 1;
                    j = i + 2;
                }
                while j < b.len() && digits < max_digits && (b'0'..=b'7').contains(&b[j]) {
                    val = val * 8 + (b[j] - b'0') as u32;
                    j += 1;
                    digits += 1;
                }
                if digits > 0 {
                    out.push((val & 0xFF) as u8);
                    i = j;
                    continue;
                }
                // \0 with no following octal digits -> NUL
                if n == b'0' {
                    out.push(0);
                    i += 2;
                    continue;
                }
                // \8 or \9: not octal -> literal backslash + char
                out.push(b'\\');
                out.push(n);
                i += 2;
                continue;
            }
            // unknown escape: backslash stays literal
            out.push(b'\\');
            out.push(n);
            i += 2;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    (out, true)
}

/// How each timestamp is produced.
#[derive(Clone)]
enum Formatter {
    /// `date(1)` invoked per line with this format string.
    Date(String),
    /// Literal text printed as-is.
    Literal(String),
}

fn timestamp(fmt: &Formatter) -> String {
    match fmt {
        Formatter::Literal(s) => s.clone(),
        Formatter::Date(f) => {
            // The reference runs `date "$FMT"` for every line.
            let out = Command::new("date")
                .arg(f)
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .output();
            match out {
                Ok(o) if o.status.success() => {
                    // $(...) strips trailing newlines
                    let mut s = String::from_utf8_lossy(&o.stdout).to_string();
                    while s.ends_with('\n') {
                        s.pop();
                    }
                    s
                }
                _ => String::new(),
            }
        }
    }
}

/// Serialized stdout shared by all annotator threads; each emitted line
/// locks briefly so O/E/I lines interleave in arrival order.
struct Out {
    lock: Mutex<()>,
}

impl Out {
    fn new() -> Self {
        Out {
            lock: Mutex::new(()),
        }
    }

    /// Write one already-formatted chunk atomically.
    fn write_chunk(&self, s: &str, flush: bool) {
        let _g = self.lock.lock().unwrap();
        let mut so = io::stdout();
        let _ = so.write_all(s.as_bytes());
        if flush {
            let _ = so.flush();
        }
    }
}

/// Emit "TS LABEL: chunk" for every line/chunk read from `reader`.
/// A final chunk without a trailing newline is printed without one.
fn annotate_stream<R: Read>(
    reader: R,
    label: &str,
    fmt: &Formatter,
    out: &Out,
    rewrite: Option<(&str, &str)>,
) {
    let mut reader = BufReader::new(reader);
    let mut buf = Vec::new();
    loop {
        buf.clear();
        match reader.read_until(b'\n', &mut buf) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        let had_nl = buf.last() == Some(&b'\n');
        if had_nl {
            buf.pop();
        }
        let ts = timestamp(fmt);
        let mut line = String::from_utf8_lossy(&buf).into_owned();
        if let Some((from, to)) = rewrite {
            if line.contains(from) {
                line = line.replace(from, to);
            }
        }
        if had_nl {
            out.write_chunk(&format!("{} {}: {}\n", ts, label, line), false);
        } else {
            out.write_chunk(&format!("{} {}: {}", ts, label, line), true);
        }
    }
}

fn annotate_bytes(data: &[u8], label: &str, fmt: &Formatter, out: &Out) {
    annotate_stream(io::Cursor::new(data.to_vec()), label, fmt, out, None);
}

/// echo a marker line through dash-echo semantics + the I annotator.
fn echo_i(msg: &str, fmt: &Formatter, out: &Out) {
    let (bytes, newline) = dash_echo(msg);
    let mut data = bytes;
    if newline {
        data.push(b'\n');
    }
    annotate_bytes(&data, "I", fmt, out);
}

/// Path of the dash wrapper script used to reproduce the reference's
/// `"$@"` execution environment (builtins + `: 84:` error lines).
fn wrapper_path() -> std::path::PathBuf {
    std::env::temp_dir().join("sigmaos-annotate-output.wrap.sh")
}

/// Ensure the wrapper script exists: 83 comment lines then `"$@"` on
/// line 84, matching the reference script's command line number.
fn ensure_wrapper() -> std::path::PathBuf {
    let p = wrapper_path();
    let mut content = String::new();
    for _ in 0..83 {
        content.push_str("# sigmaos annotate-output wrapper\n");
    }
    content.push_str("\"$@\"\n");
    if std::fs::read_to_string(&p).ok().as_deref() != Some(content.as_str()) {
        let tmp = p.with_extension("tmp");
        if std::fs::write(&tmp, &content).is_ok() {
            let _ = std::fs::rename(&tmp, &p);
        }
    }
    p
}

/// Builtins that ALWAYS terminate the reference's pipeline subshell
/// before its `echo $?` runs, breaking the exit-code protocol.
fn is_always_breaker(cmd: &str) -> bool {
    matches!(cmd, "exec" | "exit" | "return") && !cmd.contains('/')
}

/// dash special builtins: an error in any of these exits the shell
/// immediately, which likewise skips `echo $?` and breaks the protocol.
fn is_special_builtin(cmd: &str) -> bool {
    !cmd.contains('/')
        && matches!(
            cmd,
            "." | "set" | "shift" | "readonly" | "export" | "unset" | "local"
        )
}

/// Run the equivalent of `annotate-output`. `args` are the tool arguments
/// (without argv[0]); `prog_path` is argv[0] used in diagnostics.
/// Returns the process exit code.
pub fn run(args: &[String], prog_path: &str) -> i32 {
    // Option scan: +FORMAT, then -h/--help/-help; anything else breaks.
    let mut fmt_arg = String::from("+%H:%M:%S");
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if a.starts_with('+') {
            fmt_arg = a.clone();
            i += 1;
        } else if a == "-h" || a == "--help" || a == "-help" {
            let _ = io::stdout().write_all(USAGE.as_bytes());
            return 0;
        } else {
            break;
        }
    }
    let rest = &args[i..];
    if rest.is_empty() {
        let _ = io::stdout().write_all(USAGE.as_bytes());
        return 1;
    }

    let formatter = if fmt_arg.contains('%') {
        Formatter::Date(fmt_arg.clone())
    } else {
        // plainfmt: strip one leading '+' then print literally
        let lit = fmt_arg.strip_prefix('+').unwrap_or(&fmt_arg).to_string();
        Formatter::Literal(lit)
    };

    let out = Arc::new(Out::new());

    // Started line: `echo Started "$@"` — args space-joined, dash-echo
    // escapes applied to the whole line.
    let started_msg = format!("Started {}", rest.join(" "));
    echo_i(&started_msg, &formatter, &out);

    // The reference runs `"$@"` inside dash: builtins resolve as builtins
    // and errors report "<prog>: 84:". Reproduce via a wrapper script whose
    // `"$@"` sits on line 84; dash error prefixes are rewritten to prog_path.
    let wrap = ensure_wrapper();
    let mut cmd = Command::new("dash");
    cmd.arg(&wrap);
    for a in rest {
        cmd.arg(a);
    }
    let mut child = match cmd
        .stdin(Stdio::inherit())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(_) => {
            // dash missing: emulate the not-found path directly
            let msg = format!("{}: 84: {}: not found\n", prog_path, rest[0]);
            annotate_bytes(msg.as_bytes(), "E", &formatter, &out);
            echo_i("Finished with exitcode 127", &formatter, &out);
            return 127;
        }
    };

    let stdout = child.stdout.take().expect("stdout piped");
    let stderr = child.stderr.take().expect("stderr piped");

    // Concurrent O/E annotators — lines interleave in arrival order.
    let wrap_s = wrap.to_string_lossy().to_string();
    let prog_s = prog_path.to_string();
    let fmt_o = formatter.clone();
    let out_o = Arc::clone(&out);
    let o_thread = std::thread::spawn(move || {
        annotate_stream(stdout, "O", &fmt_o, &out_o, None);
    });
    let fmt_e = formatter.clone();
    let out_e = Arc::clone(&out);
    let e_thread = std::thread::spawn(move || {
        annotate_stream(
            stderr,
            "E",
            &fmt_e,
            &out_e,
            Some((wrap_s.as_str(), prog_s.as_str())),
        );
    });
    let _ = o_thread.join();
    let _ = e_thread.join();

    let status: ExitStatus = child.wait().unwrap_or_else(|_| {
        // wait failure: treat as exit 1
        Command::new("true").status().unwrap()
    });
    let code0 = exit_code_of(&status);
    if is_always_breaker(&rest[0]) || (is_special_builtin(&rest[0]) && code0 != 0) {
        // exec/exit/return kill the reference's pipeline subshell before
        // `echo $?` runs: the exit-code read comes back empty, `exit ""`
        // fails with "Illegal number" on stderr, and the process exits 2.
        // Bare `exec` (no args) still lets `echo $?` run first -> "E: 0".
        if rest[0] == "exec" && rest.len() == 1 {
            let ts = timestamp(&formatter);
            out.write_chunk(&format!("{} E: 0\n", ts), false);
        }
        echo_i("Finished with exitcode 2", &formatter, &out);
        let mut so = io::stderr();
        let _ = writeln!(so, "{}: 88: exit: Illegal number: ", prog_path);
        return 2;
    }
    echo_i(
        &format!("Finished with exitcode {}", code0),
        &formatter,
        &out,
    );
    code0
}

#[cfg(unix)]
fn exit_code_of(status: &ExitStatus) -> i32 {
    use std::os::unix::process::ExitStatusExt;
    if let Some(c) = status.code() {
        c
    } else if let Some(sig) = status.signal() {
        128 + sig
    } else {
        1
    }
}

#[cfg(not(unix))]
fn exit_code_of(status: &ExitStatus) -> i32 {
    status.code().unwrap_or(1)
}
