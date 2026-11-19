//! `tr lsp` over files a desugar or the checker cannot take: the
//! server stays up, the file gets one warning, and the files after it
//! get their diagnostics as before. Each check is a child process, so
//! edits that queue up behind one are checked only once.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{Value, json};

struct Session {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

impl Session {
    fn start() -> Session {
        Session::start_with(Command::new(env!("CARGO_BIN_EXE_tr")))
    }

    /// A server whose check aborts on every file holding `ABORT_MARK`.
    fn start_aborting() -> Session {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_tr"));
        cmd.env("TORAJS_CHECK_ABORT_ON", ABORT_MARK);
        Session::start_with(cmd)
    }

    fn start_with(mut cmd: Command) -> Session {
        let mut child = cmd
            .arg("lsp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let stdin = child.stdin.take().unwrap();
        let stdout = BufReader::new(child.stdout.take().unwrap());
        let mut s = Session {
            child,
            stdin,
            stdout,
        };
        s.send(json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"capabilities": {}}}));
        s.recv().expect("initialize response");
        s.send(json!({"jsonrpc": "2.0", "method": "initialized", "params": {}}));
        s
    }

    fn send(&mut self, msg: Value) {
        let body = msg.to_string();
        write!(self.stdin, "Content-Length: {}\r\n\r\n{body}", body.len()).unwrap();
        self.stdin.flush().unwrap();
    }

    /// The next message, or `None` once the server's stdout closes.
    fn recv(&mut self) -> Option<Value> {
        let mut len = None;
        loop {
            let mut line = String::new();
            if self.stdout.read_line(&mut line).unwrap() == 0 {
                return None;
            }
            let line = line.trim_end();
            if line.is_empty() {
                break;
            }
            if let Some(n) = line.strip_prefix("Content-Length: ") {
                len = Some(n.parse::<usize>().unwrap());
            }
        }
        let mut body = vec![0; len.unwrap()];
        self.stdout.read_exact(&mut body).unwrap();
        Some(serde_json::from_slice(&body).unwrap())
    }

    /// Opens `path` and gives each diagnostic published for it as
    /// (severity, line, message); `None` when the server is gone.
    fn open(&mut self, path: &Path) -> Option<Vec<(u64, u64, String)>> {
        let uri = format!("file://{}", path.display());
        let text = std::fs::read_to_string(path).unwrap();
        self.send(
            json!({"jsonrpc": "2.0", "method": "textDocument/didOpen", "params": {
                "textDocument": {"uri": uri, "languageId": "typescript", "version": 1, "text": text}
            }}),
        );
        loop {
            let m = self.recv()?;
            if m["method"] == "textDocument/publishDiagnostics" && m["params"]["uri"] == uri {
                let list = m["params"]["diagnostics"].as_array().unwrap();
                return Some(
                    list.iter()
                        .map(|d| {
                            (
                                d["severity"].as_u64().unwrap(),
                                d["range"]["start"]["line"].as_u64().unwrap(),
                                d["message"].as_str().unwrap().to_string(),
                            )
                        })
                        .collect(),
                );
            }
        }
    }

    /// The hover at (`line`, `character`) in the open `path`; `None`
    /// when the server is gone.
    fn hover(&mut self, path: &Path, line: u32, character: u32) -> Option<Value> {
        let uri = format!("file://{}", path.display());
        self.send(
            json!({"jsonrpc": "2.0", "id": 3, "method": "textDocument/hover", "params": {
                "textDocument": {"uri": uri}, "position": {"line": line, "character": character}
            }}),
        );
        loop {
            let m = self.recv()?;
            if m["id"] == 3 {
                return Some(m["result"].clone());
            }
        }
    }

    /// Shuts the server down and gives its exit code.
    fn finish(mut self) -> Option<i32> {
        self.send(json!({"jsonrpc": "2.0", "id": 2, "method": "shutdown", "params": null}));
        self.recv().expect("shutdown response");
        self.send(json!({"jsonrpc": "2.0", "method": "exit", "params": null}));
        drop(self.stdin);
        self.child.wait().unwrap().code()
    }
}

fn project(tag: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("tr-lsp-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for (name, src) in files {
        std::fs::write(dir.join(name), src).unwrap();
    }
    dir
}

const MISMATCH: &str = "const x: number = \"a\";\nconsole.log(x);\n";
const MISMATCH_MSG: &str = "type mismatch on `x`: declared Number, init has Literal(Str(\"a\"))";

fn assert_unfinished(diags: &[(u64, u64, String)]) {
    assert_eq!(diags.len(), 1, "{diags:?}");
    let (severity, line, message) = &diags[0];
    assert_eq!((*severity, *line), (2, 0), "{diags:?}");
    assert!(
        message
            .starts_with("the checker did not finish; type diagnostics for this file are omitted"),
        "{message}"
    );
}

/// The text that makes a server started with
/// [`Session::start_aborting`] abort its check.
const ABORT_MARK: &str = "abort-the-check-here";

/// Files whose check aborts: the server stays up, each gets one
/// warning, and the file after them its diagnostics.
#[test]
fn a_file_the_check_aborts_on_leaves_the_server_up() {
    let marked = format!("// {ABORT_MARK}\nconst x: number = 1;\n");
    let dir = project(
        "abort",
        &[
            ("one.ts", marked.as_str()),
            ("two.ts", marked.as_str()),
            ("err.ts", MISMATCH),
        ],
    );
    let mut s = Session::start_aborting();
    let one = s
        .open(&dir.join("one.ts"))
        .expect("server gone after one.ts");
    assert_unfinished(&one);
    let two = s
        .open(&dir.join("two.ts"))
        .expect("server gone after two.ts");
    assert_unfinished(&two);
    let err = s.open(&dir.join("err.ts")).expect("server gone");
    assert_eq!(err, vec![(1, 0, MISMATCH_MSG.to_string())]);
    assert_eq!(s.finish(), Some(0));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A field on a subclass of `Map`, which the class desugar refuses: one
/// error, no abort. A class whose parent is declared after it throws
/// where it is written, so its file checks clean.
#[test]
fn a_file_the_desugar_refuses_gets_its_refusal() {
    let dir = project(
        "refused",
        &[
            (
                "map.ts",
                "export class Reg extends Map<string, number> { count = 0; \
                 constructor(n: number) { if (n) { super(); } else { super(); } } }\n",
            ),
            ("later.ts", "export class D extends B {}  class B {}\n"),
        ],
    );
    let mut s = Session::start();
    let diags = s.open(&dir.join("map.ts")).expect("server gone");
    assert_eq!(diags.len(), 1, "{diags:?}");
    let (severity, _, message) = &diags[0];
    assert_eq!(*severity, 1, "{diags:?}");
    assert!(message.starts_with("not yet supported: "), "{message}");
    let later = s.open(&dir.join("later.ts")).expect("server gone");
    assert_eq!(later, vec![]);
    assert_eq!(s.finish(), Some(0));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Ordinary files: a type error, a clean file, and an error through an
/// import resolved next to the file.
#[test]
fn an_ordinary_file_gets_its_diagnostics() {
    let dir = project(
        "plain",
        &[
            ("err.ts", MISMATCH),
            ("ok.ts", "const x: number = 1;\nconsole.log(x);\n"),
            (
                "lib.ts",
                "export function add(a: number, b: number): number { return a + b; }\n",
            ),
            (
                "imp.ts",
                "import { add } from \"./lib\";\nconst s: string = add(1, 2);\nconsole.log(s);\n",
            ),
            ("bad.ts", "const = 1;\n"),
        ],
    );
    let mut s = Session::start();
    let err = s.open(&dir.join("err.ts")).unwrap();
    assert_eq!(err, vec![(1, 0, MISMATCH_MSG.to_string())]);
    assert_eq!(s.open(&dir.join("ok.ts")).unwrap(), vec![]);
    let imp = s.open(&dir.join("imp.ts")).unwrap();
    assert_eq!(
        imp,
        vec![(
            1,
            0,
            "type mismatch on `s`: declared String, init has Number".to_string()
        )]
    );
    let bad = s.open(&dir.join("bad.ts")).unwrap();
    assert_eq!(bad.len(), 1, "{bad:?}");
    assert!(
        bad[0].0 == 1 && bad[0].2.starts_with("parse error: "),
        "{bad:?}"
    );
    assert_eq!(s.finish(), Some(0));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A hover over a file the checker cannot take answers nothing and
/// leaves the server up; a hover over an ordinary file still answers.
#[test]
fn a_hover_the_checker_cannot_answer_leaves_the_server_up() {
    let dir = project(
        "hover",
        &[
            (
                "map.ts",
                "export class Reg extends Map<string, number> { count = 0; }\n",
            ),
            ("ok.ts", "const n = 41 + 1;\nconsole.log(n);\n"),
        ],
    );
    let mut s = Session::start();
    s.open(&dir.join("map.ts")).expect("server gone");
    let none = s.hover(&dir.join("map.ts"), 0, 40).expect("server gone");
    assert_eq!(none, Value::Null);
    s.open(&dir.join("ok.ts")).expect("server gone");
    let n = s.hover(&dir.join("ok.ts"), 1, 12).expect("server gone");
    let shown = n["contents"]["value"].as_str().unwrap_or("");
    assert!(shown.starts_with("```typescript\n"), "{n}");
    assert_eq!(s.finish(), Some(0));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// An open and twenty edits sent at once: the edits queue behind the
/// open's check, and an edit with a later one queued is not checked.
#[test]
fn edits_queued_behind_a_check_are_checked_once() {
    let dir = project("burst", &[("burst.ts", "const x: number = 1;\n")]);
    let uri = format!("file://{}", dir.join("burst.ts").display());
    let mut s = Session::start();
    let mut burst = String::new();
    let mut frame = |msg: Value| {
        let body = msg.to_string();
        burst.push_str(&format!("Content-Length: {}\r\n\r\n{body}", body.len()));
    };
    frame(
        json!({"jsonrpc": "2.0", "method": "textDocument/didOpen", "params": {
            "textDocument": {"uri": uri, "languageId": "typescript", "version": 1,
                             "text": "const x: number = 1;\n"}
        }}),
    );
    for v in 2..=21 {
        let text = if v == 21 {
            MISMATCH.to_string()
        } else {
            format!("const x: number = {v};\n")
        };
        frame(
            json!({"jsonrpc": "2.0", "method": "textDocument/didChange", "params": {
                "textDocument": {"uri": uri, "version": v}, "contentChanges": [{"text": text}]
            }}),
        );
    }
    frame(
        json!({"jsonrpc": "2.0", "id": 4, "method": "textDocument/definition", "params": {
            "textDocument": {"uri": uri}, "position": {"line": 0, "character": 0}
        }}),
    );
    s.stdin.write_all(burst.as_bytes()).unwrap();
    s.stdin.flush().unwrap();
    let mut published = Vec::new();
    loop {
        let m = s.recv().expect("server gone");
        if m["id"] == 4 {
            break;
        }
        if m["method"] == "textDocument/publishDiagnostics" {
            published.push(m["params"]["diagnostics"].clone());
        }
    }
    assert!(published.len() < 21, "{} publishes", published.len());
    let last = published.last().unwrap();
    assert_eq!(last[0]["message"], MISMATCH_MSG, "{last}");
    assert_eq!(s.finish(), Some(0));
    std::fs::remove_dir_all(&dir).unwrap();
}
