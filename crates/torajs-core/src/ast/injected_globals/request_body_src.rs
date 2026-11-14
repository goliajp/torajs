//! The body extraction of a `Request` (Fetch Standard §5.2 "extract a
//! body"), injected ahead of the class ([`super::request_src`]).
//!
//! A body is a byte sequence and the type the extraction implies ("" for
//! none). A `BufferSource` is copied, a detached buffer holding no bytes;
//! anything that is not one of the `BodyInit` interfaces is the
//! `USVString` WebIDL converts it to. A `Blob` ([`BLOB_KIND`]), a
//! `URLSearchParams` ([`PARAMS_KIND`]) and a `FormData` ([`FORM_KIND`])
//! are told apart only in a program that has the class, which is the
//! only one in which such a value can reach the constructor. A
//! `ReadableStream` body is refused with a `TypeError` saying it is not
//! supported yet.

/// The body record and the extraction; `$BODY_KINDS` is where the
/// branches of the classes the program has go.
const SRC: &str = r#"
class __Request_Body {
  bytes: Uint8Array;
  type: string;
  constructor(bytes: Uint8Array, type: string) {
    this.bytes = bytes;
    this.type = type;
  }
}
function __Request_copy(b: any): Uint8Array {
  if (b instanceof ArrayBuffer) {
    return b.detached ? new Uint8Array(0) : new Uint8Array(new Uint8Array(b));
  }
  if (b.buffer.detached) {
    return new Uint8Array(0);
  }
  return new Uint8Array(new Uint8Array(b.buffer, b.byteOffset, b.byteLength));
}
function __Request_extract(b: any): __Request_Body {
  if (typeof b === "object" || typeof b === "function") {
    if (b instanceof ArrayBuffer || ArrayBuffer.isView(b)) {
      return new __Request_Body(__Request_copy(b), "");
    }
$BODY_KINDS    const tag: any = b[Symbol.toStringTag];
    if (tag === "ReadableStream") {
      throw new TypeError("A ReadableStream body is not supported yet");
    }
  } else if (typeof b === "symbol") {
    throw new TypeError("Cannot convert a Symbol value to a string");
  }
  return new __Request_Body(__torajs_text_encode(`${b}`), "text/plain;charset=UTF-8");
}
"#;

/// The branch of a program that has `Blob`.
const BLOB_KIND: &str = r#"    const blob = __Blob_bytes(b);
    if (blob !== null) {
      const type: string = b.type;
      return new __Request_Body(blob, type);
    }
"#;

/// The branch of a program that has `URLSearchParams` (`$P`).
const PARAMS_KIND: &str = r#"    if (b instanceof $P) {
      const p: $P = b;
      return new __Request_Body(__torajs_text_encode(p.toString()), "application/x-www-form-urlencoded;charset=UTF-8");
    }
"#;

/// The branch of a program that has `FormData` (`$FD`).
const FORM_KIND: &str = r#"    if (b instanceof $FD) {
      return __Request_multipart(b);
    }
"#;

/// The `multipart/form-data` encoding (HTML §4.10.21.8) of a FormData's
/// entry list; `$FILE_PART` is where [`FILE_PART`] goes when its
/// entries may hold a `File`. Line breaks in names and string values
/// are normalized to CRLF, and a `"`, CR or LF in a name or file name is
/// percent-encoded. The boundary is random, as the UA chooses it.
const MULTIPART: &str = r#"
function __Request_crlf(s: string): string {
  let out = "";
  for (let i = 0; i < s.length; i++) {
    const c = s.charCodeAt(i);
    if (c === 13) {
      out += "\r\n";
      if (i + 1 < s.length && s.charCodeAt(i + 1) === 10) {
        i++;
      }
    } else if (c === 10) {
      out += "\r\n";
    } else {
      out += s.charAt(i);
    }
  }
  return out;
}
function __Request_quote(s: string): string {
  return s.replaceAll("\n", "%0A").replaceAll("\r", "%0D").replaceAll("\"", "%22");
}
function __Request_multipart(fd: any): __Request_Body {
  let boundary = "----formdata-torajs-";
  for (let i = 0; i < 16; i++) {
    boundary += Math.floor(Math.random() * 16).toString(16);
  }
  const chunks: Uint8Array[] = [];
  for (const e of fd) {
    const name: string = e[0];
    const v: any = e[1];
    const head = "--" + boundary + "\r\nContent-Disposition: form-data; name=\"" + __Request_quote(__Request_crlf(name)) + "\"";
    if (typeof v === "string") {
      chunks.push(__torajs_text_encode(head + "\r\n\r\n" + __Request_crlf(v) + "\r\n"));
    }$FILE_PART
  }
  chunks.push(__torajs_text_encode("--" + boundary + "--\r\n"));
  let n = 0;
  for (let i = 0; i < chunks.length; i++) {
    n += chunks[i].length;
  }
  const out = new Uint8Array(n);
  let at = 0;
  for (let i = 0; i < chunks.length; i++) {
    out.set(chunks[i], at);
    at += chunks[i].length;
  }
  return new __Request_Body(out, "multipart/form-data; boundary=" + boundary);
}
"#;

/// A `File` entry's part.
const FILE_PART: &str = r#" else {
      const f: any = v;
      const fname: string = f.name;
      const ftype: string = f.type;
      chunks.push(__torajs_text_encode(head + "; filename=\"" + __Request_quote(fname) + "\"\r\nContent-Type: " + (ftype === "" ? "application/octet-stream" : ftype) + "\r\n\r\n"));
      const bytes: any = __Blob_bytes(f);
      chunks.push(bytes);
      chunks.push(__torajs_text_encode("\r\n"));
    }"#;

/// `blob()` of a program that has `Blob`: the bytes go to the class
/// through the hand-off its constructor takes.
const BLOB_READER: &str = r#"  blob(): Promise<Blob> {
    if (this.#used) {
      return Promise.reject(new TypeError("Body already used"));
    }
    const type = this.#headers.get("content-type");
    __Blob_next = this.#bytes();
    __Blob_nextType = type === null ? "" : __Blob_type(type);
    return Promise.resolve(new Blob());
  }
"#;

/// `blob()` of a program whose `Blob` is its own class.
const NO_BLOB_READER: &str = r#"  blob(): Promise<any> {
    return Promise.reject(new TypeError("Request.blob() is not supported yet"));
  }
"#;

/// `blob()` of a program that has `Blob` or not.
pub(super) fn reader(blob: bool) -> &'static str {
    if blob { BLOB_READER } else { NO_BLOB_READER }
}

/// The extraction with the branches of the classes a program has: its
/// `Blob` when `blob`, and its `URLSearchParams` and `FormData` classes
/// as named.
pub(super) fn src(blob: bool, params: Option<&str>, form: Option<&str>) -> String {
    let mut kinds = String::new();
    if blob {
        kinds.push_str(BLOB_KIND);
    }
    if let Some(p) = params {
        kinds.push_str(&PARAMS_KIND.replace("$P", p));
    }
    if let Some(fd) = form {
        kinds.push_str(&FORM_KIND.replace("$FD", fd));
    }
    let mut out = SRC.replace("$BODY_KINDS", &kinds);
    if form.is_some() {
        let file = if blob { FILE_PART } else { "" };
        out.push_str(&MULTIPART.replace("$FILE_PART", file));
    }
    out
}
