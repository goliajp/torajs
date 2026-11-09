//! A document's diagnostics and hovers, made in a child process. Some legal files
//! make a desugar or the checker panic (a field on a `Map` subclass, a
//! class whose parent is declared after it), and tr aborts on a panic,
//! which in the server would end every editor feature at once. The
//! child, `tr __lsp-child <request> <uri> ...` with the document's
//! text on stdin, writes its answer as JSON on stdout; when it does
//! not exit cleanly a document's diagnostics are one warning and a
//! hover is none.
//!
//! The server waits for each child before it reads the next message,
//! so no child outlives the request that started it while the server
//! runs. A server killed mid-wait leaves a child that reads to the end
//! of its stdin (closed with the server), checks a finite text and
//! exits, at the latest when its write to the closed stdout fails.

use std::io::{Read, Write};
use std::process::{Command, ExitCode, Stdio};

use lsp_types::{Diagnostic, DiagnosticSeverity, Hover, Position, Uri};

use super::hover::compute_hover;
use super::{compute_diagnostics, error_at_origin};

/// The hidden command that makes `tr` the child.
pub(crate) const COMMAND: &str = "__lsp-child";

/// The diagnostics of `text`, the document at `uri`, from a child.
pub(super) fn diagnostics(uri: &Uri, text: &str) -> Vec<Diagnostic> {
    match ask(&["diagnostics", uri.as_str()], text) {
        Ok(diags) => diags,
        Err(why) => vec![unfinished(why)],
    }
}

/// The hover at `pos` in `text`, the document at `uri`, from a child.
pub(super) fn hover(uri: &Uri, text: &str, pos: Position) -> Option<Hover> {
    let (line, character) = (pos.line.to_string(), pos.character.to_string());
    ask(&["hover", uri.as_str(), &line, &character], text)
        .ok()
        .flatten()
}

/// What a child given `args` and `text` wrote when it exited cleanly;
/// otherwise the first line it printed on stderr (a panic's message).
fn ask<T: serde::de::DeserializeOwned>(args: &[&str], text: &str) -> Result<T, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut child = Command::new(exe)
        .arg(COMMAND)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    // the child reads all of stdin before it writes anything, so this
    // write cannot wait on a full stdout pipe; dropping stdin ends the read
    let wrote = child.stdin.take().map(|mut w| w.write_all(text.as_bytes()));
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let stderr = String::from_utf8_lossy(&out.stderr);
    let first = stderr.lines().next().unwrap_or("").trim().to_string();
    if !out.status.success() {
        return Err(first);
    }
    if let Some(Err(e)) = wrote {
        return Err(e.to_string());
    }
    serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())
}

/// The warning a document gets when its child did not finish.
fn unfinished(why: String) -> Diagnostic {
    let mut message =
        "the checker did not finish; type diagnostics for this file are omitted".to_string();
    if !why.is_empty() {
        message.push_str(&format!(" ({why})"));
    }
    let mut d = error_at_origin(message);
    d.severity = Some(DiagnosticSeverity::WARNING);
    d
}

const USAGE: &str = "diagnostics <uri> | hover <uri> <line> <character>";

/// The child: `diagnostics <uri>` answers the diagnostics of the
/// document at `uri`, `hover <uri> <line> <character>` the hover at
/// that position, the text read from stdin, as JSON on stdout.
pub(crate) fn serve(args: &[String]) -> ExitCode {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let uri = args.get(1).and_then(|s| s.parse::<Uri>().ok());
    let (request, Some(uri)) = (args.first().copied(), uri) else {
        eprintln!("error: {COMMAND} {USAGE}");
        return ExitCode::from(2);
    };
    let num = |i: usize| args.get(i).and_then(|s| s.parse::<u32>().ok());
    let mut text = String::new();
    if let Err(e) = std::io::stdin().read_to_string(&mut text) {
        eprintln!("error: {COMMAND}: {e}");
        return ExitCode::from(2);
    }
    let answer = match request {
        Some("diagnostics") => serde_json::to_value(compute_diagnostics(&uri, &text)),
        Some("hover") => {
            let (Some(line), Some(character)) = (num(2), num(3)) else {
                eprintln!("error: {COMMAND} {USAGE}");
                return ExitCode::from(2);
            };
            serde_json::to_value(compute_hover(&uri, &text, Position { line, character }))
        }
        _ => {
            eprintln!("error: {COMMAND} {USAGE}");
            return ExitCode::from(2);
        }
    };
    match answer.and_then(|v| serde_json::to_writer(std::io::stdout().lock(), &v)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {COMMAND}: {e}");
            ExitCode::from(2)
        }
    }
}
