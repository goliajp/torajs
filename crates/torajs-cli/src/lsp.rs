//! v0.3 #5 LSP server. Speaks Language Server Protocol over stdio
//! so VS Code (and any other LSP-aware editor) can run `tr lsp` as
//! a subprocess and get diagnostics / hover / goto-def for `.ts`
//! sources, sharing the exact lex+parse+check pipeline that
//! `tr build` / `tr run` use.
//!
//! Phase order (per RFC 20260505-lsp-server-skeleton.md):
//!   L-1  initialize / shutdown handshake (DONE)
//!   L-2  document state + check.rs errors → diagnostics (THIS FILE)
//!   L-3  hover (type lookup)
//!   L-4  goto-def
//!   L-5  VS Code extension scaffold + .vsix package
//!   L-6  latency tuning to < 50 ms on 1 K-line file

mod hover;
pub(crate) mod isolate;
mod text_intel;

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::mpsc;

use lsp_server::{Connection, Message, Notification, Request, Response};
use lsp_types::{
    Diagnostic, DiagnosticSeverity, DidChangeTextDocumentParams, DidCloseTextDocumentParams,
    DidOpenTextDocumentParams, GotoDefinitionParams, GotoDefinitionResponse, HoverParams,
    HoverProviderCapability, InitializeParams, InitializeResult, Location, OneOf, Position,
    PublishDiagnosticsParams, Range, ServerCapabilities, ServerInfo, TextDocumentSyncCapability,
    TextDocumentSyncKind, Uri,
};

use text_intel::{byte_to_position, compute_definition};

const SERVER_NAME: &str = "tr";
const SERVER_VERSION: &str = env!("CARGO_PKG_VERSION");

#[allow(clippy::mutable_key_type)] // lsp_types::Uri hashes and compares by `as_str()` only
pub fn run() -> Result<(), Box<dyn std::error::Error + Sync + Send>> {
    let (connection, io_threads) = Connection::stdio();

    let capabilities = ServerCapabilities {
        text_document_sync: Some(TextDocumentSyncCapability::Kind(TextDocumentSyncKind::FULL)),
        hover_provider: Some(HoverProviderCapability::Simple(true)),
        definition_provider: Some(OneOf::Left(true)),
        ..Default::default()
    };

    let server_info = ServerInfo {
        name: SERVER_NAME.into(),
        version: Some(SERVER_VERSION.into()),
    };

    let (initialize_id, initialize_params) = connection.initialize_start()?;
    let _params: InitializeParams = serde_json::from_value(initialize_params).unwrap_or_default();

    let initialize_result = InitializeResult {
        capabilities,
        server_info: Some(server_info),
    };
    connection.initialize_finish(initialize_id, serde_json::to_value(initialize_result)?)?;

    // L-2 — in-memory document store. Keyed by Uri (file:// or
    // untitled:); value is the latest full text. didChange (Full
    // sync mode) overwrites; didClose removes.
    let mut docs: HashMap<Uri, String> = HashMap::new();

    // lsp-server hands over one message at a time (a rendezvous
    // channel), so a thread moves them into an unbounded queue: the
    // messages that arrived while the last one was handled are then
    // all in sight, and an edit whose document has a later edit or
    // close among them is not checked, since its diagnostics would be
    // replaced at once
    let inbox = queue(connection.receiver.clone());
    let mut pending: VecDeque<Message> = VecDeque::new();
    loop {
        let Some(msg) = pending.pop_front().or_else(|| inbox.recv().ok()) else {
            break;
        };
        pending.extend(inbox.try_iter());
        match msg {
            Message::Request(req) if req.method == "shutdown" => {
                connection
                    .sender
                    .send(Response::new_ok(req.id, ()).into())?;
                expect_exit(&inbox, &mut pending)?;
                break;
            }
            Message::Request(req) => handle_request(&connection, &docs, req)?,
            Message::Notification(notif) => {
                handle_notification(&connection, &mut docs, notif, &pending)?;
            }
            Message::Response(_) => {}
        }
    }

    // Dropping the connection releases its sender, which lets the
    // writer io thread observe channel-disconnect and exit cleanly.
    // Without this, io_threads.join() blocks forever on the writer.
    drop(connection);
    io_threads.join()?;
    Ok(())
}

#[allow(clippy::mutable_key_type)] // lsp_types::Uri hashes and compares by `as_str()` only
fn handle_notification(
    connection: &Connection,
    docs: &mut HashMap<Uri, String>,
    notif: Notification,
    pending: &VecDeque<Message>,
) -> Result<(), Box<dyn std::error::Error + Sync + Send>> {
    match notif.method.as_str() {
        "textDocument/didOpen" => {
            let p: DidOpenTextDocumentParams = serde_json::from_value(notif.params)?;
            let uri = p.text_document.uri.clone();
            let text = p.text_document.text;
            docs.insert(uri.clone(), text.clone());
            publish_diagnostics(connection, &uri, &text)?;
        }
        "textDocument/didChange" => {
            let p: DidChangeTextDocumentParams = serde_json::from_value(notif.params)?;
            let uri = p.text_document.uri.clone();
            // Full-sync mode: changes is a single-element vec with
            // the entire new text. (Per the capability we declared.)
            if let Some(change) = p.content_changes.into_iter().next() {
                docs.insert(uri.clone(), change.text.clone());
                if !superseded(pending, &uri) {
                    publish_diagnostics(connection, &uri, &change.text)?;
                }
            }
        }
        "textDocument/didClose" => {
            let p: DidCloseTextDocumentParams = serde_json::from_value(notif.params)?;
            docs.remove(&p.text_document.uri);
            // Clear diagnostics on close so the editor stops showing
            // stale squiggles.
            send_diagnostics(connection, &p.text_document.uri, Vec::new())?;
        }
        _ => {
            // initialized / didSave / configuration noise — ignore.
        }
    }
    Ok(())
}

/// After shutdown, as lsp-server's own `handle_shutdown`: the next
/// message must be exit.
fn expect_exit(
    inbox: &mpsc::Receiver<Message>,
    pending: &mut VecDeque<Message>,
) -> Result<(), Box<dyn std::error::Error + Sync + Send>> {
    let next = match pending.pop_front() {
        Some(m) => Ok(m),
        None => inbox.recv_timeout(std::time::Duration::from_secs(30)),
    };
    match next {
        Ok(Message::Notification(n)) if n.method == "exit" => Ok(()),
        Ok(m) => Err(format!("unexpected message during shutdown: {m:?}").into()),
        Err(e) => Err(format!("unexpected error during shutdown: {e}").into()),
    }
}

/// The messages of `from`, moved by a thread into an unbounded queue.
/// The thread ends when `from` ends (lsp-server's reader stops at
/// stdin's end or at exit) or when the queue's receiver is dropped.
fn queue<I>(from: I) -> mpsc::Receiver<Message>
where
    I: IntoIterator<Item = Message> + Send + 'static,
{
    let (to, queue) = mpsc::channel();
    std::thread::spawn(move || {
        for m in from {
            if to.send(m).is_err() {
                break;
            }
        }
    });
    queue
}

/// Whether `pending` holds a later edit or close of the document at `uri`.
fn superseded(pending: &VecDeque<Message>, uri: &Uri) -> bool {
    pending.iter().any(|m| match m {
        Message::Notification(n) => {
            matches!(
                n.method.as_str(),
                "textDocument/didChange" | "textDocument/didClose"
            ) && n.params["textDocument"]["uri"].as_str() == Some(uri.as_str())
        }
        _ => false,
    })
}

fn publish_diagnostics(
    connection: &Connection,
    uri: &Uri,
    text: &str,
) -> Result<(), Box<dyn std::error::Error + Sync + Send>> {
    send_diagnostics(connection, uri, isolate::diagnostics(uri, text))
}

fn send_diagnostics(
    connection: &Connection,
    uri: &Uri,
    diags: Vec<Diagnostic>,
) -> Result<(), Box<dyn std::error::Error + Sync + Send>> {
    let params = PublishDiagnosticsParams {
        uri: uri.clone(),
        diagnostics: diags,
        version: None,
    };
    let notif = Notification::new("textDocument/publishDiagnostics".into(), params);
    connection.sender.send(Message::Notification(notif))?;
    Ok(())
}

/// The grammar a document's extension picks; a non-file Uri reads as
/// TypeScript.
fn dialect_of_uri(uri: &Uri) -> torajs_core::parser::Dialect {
    uri_to_file_path(uri).map_or(torajs_core::parser::Dialect::Ts, |p| {
        torajs_core::parser::Dialect::of_path(&p)
    })
}

/// `file://` Uri → filesystem path. lsp-types ≥ 0.96 replaced the
/// `url` crate's `Url` (which had `to_file_path`) with a thin
/// `fluent_uri` newtype that only exposes raw components, so the
/// scheme check + percent-decode live here. Non-file schemes (and
/// undecodable bytes) answer `None` — the caller falls back to `"."`.
fn uri_to_file_path(uri: &Uri) -> Option<PathBuf> {
    if uri.scheme()?.as_str() != "file" {
        return None;
    }
    let raw = uri.path().as_str();
    let bytes = raw.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = |b: u8| (b as char).to_digit(16).map(|d| d as u8);
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex(bytes[i + 1]), hex(bytes[i + 2]))
        {
            out.push(hi * 16 + lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    Some(PathBuf::from(String::from_utf8(out).ok()?))
}

/// Run lex → parse → desugars → check on `text`. Convert each
/// resulting error string into an LSP `Diagnostic`.
///
/// L-2 minimum: every diagnostic is anchored at the file's first
/// character (Range { start: 0:0, end: 0:1 }) since check.rs's
/// errors don't carry source spans yet. The error message text
/// still surfaces in the editor's hover-over-squiggle popup, so
/// users see WHAT is wrong even when the squiggle position isn't
/// exact. L-2.b refactors check.rs to attach real spans (~80-100
/// push sites).
/// The server runs this in a child process (see [`isolate`]): tr
/// aborts on a panic, and a desugar or the checker panics on some
/// legal files.
fn compute_diagnostics(uri: &Uri, text: &str) -> Vec<Diagnostic> {
    let dialect = dialect_of_uri(uri);
    let tokens = match torajs_core::lexer::tokenize_as(text, false, dialect) {
        Ok(t) => t,
        Err(e) => return vec![error_at_origin(format!("lex error: {e}"))],
    };
    let mut ast = match torajs_core::parser::parse_program(text, &tokens, false, dialect) {
        Ok(a) => a,
        Err(e) => return vec![error_at_origin(format!("parse error: {e}"))],
    };
    ast.source = text.to_string();
    ast.warm_newline_cache();
    if let Err(e) = torajs_core::ast::desugar_jsx(&mut ast, 0, 0, text) {
        return vec![error_at_origin(e)];
    }

    // Imports resolve relative to a file:// document's directory;
    // a failure is one import-error diagnostic.
    let entry = uri_to_file_path(uri);
    let base_dir = entry
        .as_ref()
        .and_then(|p| p.parent().map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."));
    if let Err(e) = torajs_core::modules::resolve_imports(
        &mut ast,
        &base_dir,
        entry.as_deref(),
        torajs_core::modules::DEFAULT_CONDITIONS,
    ) {
        return vec![error_at_origin(format!("import error: {e}"))];
    }

    if let Err(msgs) = crate::check_desugar::desugar_for_check(&mut ast) {
        return msgs.into_iter().map(error_at_origin).collect();
    }

    // T-04 (v0.3.0) — switch to the diagnostic stream so warnings
    // surface alongside errors and per-site spans (where attached)
    // anchor the editor squiggle. Sentinel span (0, 0) still falls
    // back to file:1:1 via `byte_to_position` returning (0, 0).
    let text_for_pos = ast.source.clone();
    torajs_core::check::collect_diagnostics(&ast)
        .into_iter()
        .map(|d| diagnostic_from_core(&text_for_pos, d))
        .collect()
}

/// Build a single-character diagnostic at file:1:1 — used by the
/// pre-typecheck error paths (lex / parse / import resolution) where
/// no Diagnostic span is available because the typechecker hasn't
/// run yet.
fn error_at_origin(message: String) -> Diagnostic {
    Diagnostic {
        range: Range {
            start: Position {
                line: 0,
                character: 0,
            },
            end: Position {
                line: 0,
                character: 1,
            },
        },
        severity: Some(DiagnosticSeverity::ERROR),
        code: None,
        code_description: None,
        source: Some(SERVER_NAME.into()),
        message,
        related_information: None,
        tags: None,
        data: None,
    }
}

/// T-04 (v0.3.0) — convert torajs_core::check::Diagnostic to LSP
/// Diagnostic. Span (start = 0, end = 0) is the sentinel for
/// "no source location attached" and renders as the file:1:1
/// single-char range; once a push site attaches a real span via
/// `push_err_at(eid, msg)`, the squiggle lands at the correct
/// `byte_to_position(span.start)..byte_to_position(span.end)`.
fn diagnostic_from_core(text: &str, d: torajs_core::check::Diagnostic) -> Diagnostic {
    let range = if d.span.start == 0 && d.span.end == 0 {
        Range {
            start: Position {
                line: 0,
                character: 0,
            },
            end: Position {
                line: 0,
                character: 1,
            },
        }
    } else {
        Range {
            start: byte_to_position(text, d.span.start),
            end: byte_to_position(text, d.span.end),
        }
    };
    let severity = Some(match d.severity {
        torajs_core::check::Severity::Error => DiagnosticSeverity::ERROR,
        torajs_core::check::Severity::Warning => DiagnosticSeverity::WARNING,
    });
    Diagnostic {
        range,
        severity,
        code: None,
        code_description: None,
        source: Some(SERVER_NAME.into()),
        message: d.message,
        related_information: None,
        tags: None,
        data: None,
    }
}

#[allow(clippy::mutable_key_type)] // lsp_types::Uri hashes and compares by `as_str()` only
fn handle_request(
    connection: &Connection,
    docs: &HashMap<Uri, String>,
    req: Request,
) -> Result<(), Box<dyn std::error::Error + Sync + Send>> {
    let response = match req.method.as_str() {
        "textDocument/hover" => {
            let p: HoverParams = match serde_json::from_value(req.params) {
                Ok(p) => p,
                Err(e) => {
                    return send_err(connection, req.id, format!("hover params: {e}"));
                }
            };
            let uri = p.text_document_position_params.text_document.uri;
            let pos = p.text_document_position_params.position;
            let hover = docs
                .get(&uri)
                .and_then(|text| isolate::hover(&uri, text, pos));
            Response::new_ok(req.id, hover)
        }
        "textDocument/definition" => {
            let p: GotoDefinitionParams = match serde_json::from_value(req.params) {
                Ok(p) => p,
                Err(e) => {
                    return send_err(connection, req.id, format!("definition params: {e}"));
                }
            };
            let uri = p.text_document_position_params.text_document.uri;
            let pos = p.text_document_position_params.position;
            let location = docs
                .get(&uri)
                .and_then(|text| compute_definition(text, pos))
                .map(|range| Location {
                    uri: uri.clone(),
                    range,
                });
            let resp: Option<GotoDefinitionResponse> = location.map(GotoDefinitionResponse::Scalar);
            Response::new_ok(req.id, resp)
        }
        _ => Response::new_err(
            req.id.clone(),
            lsp_server::ErrorCode::MethodNotFound as i32,
            format!("tr lsp does not yet handle request `{}`", req.method),
        ),
    };
    connection.sender.send(Message::Response(response))?;
    Ok(())
}

fn send_err(
    connection: &Connection,
    id: lsp_server::RequestId,
    msg: String,
) -> Result<(), Box<dyn std::error::Error + Sync + Send>> {
    let resp = Response::new_err(id, lsp_server::ErrorCode::InvalidParams as i32, msg);
    connection.sender.send(Message::Response(resp))?;
    Ok(())
}

#[cfg(test)]
mod tests;
