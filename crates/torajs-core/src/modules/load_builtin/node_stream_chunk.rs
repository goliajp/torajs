//! The `stream` module's source, chunk handling: which encodings a
//! stream accepts, the check a byte stream applies to each chunk, a
//! string's UTF-8 bytes, and how a Readable's chunks pass through
//! its decoder.

pub(super) const SRC: &str = r#"
// how Node names a wrongly typed argument's value
function __receivedText(v: any): string {
  if (v === null || v === undefined) return " Received " + String(v);
  if (typeof v === "function") return " Received function " + v.name;
  if (typeof v === "object") {
    const ctor = v.constructor;
    if (ctor !== undefined && ctor !== null && typeof ctor.name === "string" && ctor.name.length > 0)
      return " Received an instance of " + ctor.name;
    return " Received an instance of Object";
  }
  let shown = typeof v === "string" ? "'" + v + "'" : typeof v === "bigint" ? String(v) + "n" : String(v);
  if (shown.length > 28) shown = shown.slice(0, 25) + "...";
  return " Received type " + typeof v + " (" + shown + ")";
}

function __errChunkType(chunk: any): Error {
  return new StreamTypeError(
    'The "chunk" argument must be of type string or an instance of Buffer, TypedArray, or DataView.' + __receivedText(chunk),
    "ERR_INVALID_ARG_TYPE",
  );
}

// the encodings Node knows; tr decodes and encodes UTF-8 only, and
// refuses the others rather than read their bytes as UTF-8
const __knownEncodings = ["utf8", "utf-8", "ucs2", "ucs-2", "utf16le", "utf-16le", "latin1", "binary", "base64", "base64url", "hex", "ascii"];

// `knownOnly`: the encoding only names how the caller's own code reads
// the chunk, so any encoding Node knows passes
function __checkEncoding(enc: any, knownOnly: boolean): void {
  if (enc === undefined || enc === null || enc === "buffer") return;
  const e = String(enc).toLowerCase();
  if (e === "utf8" || e === "utf-8") return;
  if (__knownEncodings.indexOf(e) < 0) throw new StreamTypeError("Unknown encoding: " + String(enc), "ERR_UNKNOWN_ENCODING");
  if (knownOnly) return;
  throw new StreamTypeError("The argument 'encoding' is not supported. Received '" + String(enc) + "'", "ERR_INVALID_ARG_VALUE");
}

function __utf8Bytes(s: string): Uint8Array {
  let n = 0;
  for (let i = 0; i < s.length; i++) {
    const c = s.charCodeAt(i);
    if (c < 0x80) n += 1;
    else if (c < 0x800) n += 2;
    else if (c >= 0xd800 && c <= 0xdbff && i + 1 < s.length && s.charCodeAt(i + 1) >= 0xdc00 && s.charCodeAt(i + 1) <= 0xdfff) {
      n += 4;
      i++;
    } else n += 3;
  }
  const out = new Uint8Array(n);
  let at = 0;
  for (let i = 0; i < s.length; i++) {
    let c = s.charCodeAt(i);
    if (c < 0x80) {
      out[at++] = c;
    } else if (c < 0x800) {
      out[at++] = 0xc0 | (c >> 6);
      out[at++] = 0x80 | (c & 0x3f);
    } else if (c >= 0xd800 && c <= 0xdbff && i + 1 < s.length && s.charCodeAt(i + 1) >= 0xdc00 && s.charCodeAt(i + 1) <= 0xdfff) {
      c = 0x10000 + ((c - 0xd800) << 10) + (s.charCodeAt(i + 1) - 0xdc00);
      i++;
      out[at++] = 0xf0 | (c >> 18);
      out[at++] = 0x80 | ((c >> 12) & 0x3f);
      out[at++] = 0x80 | ((c >> 6) & 0x3f);
      out[at++] = 0x80 | (c & 0x3f);
    } else {
      // a lone surrogate encodes as U+FFFD
      if (c >= 0xd800 && c <= 0xdfff) c = 0xfffd;
      out[at++] = 0xe0 | (c >> 12);
      out[at++] = 0x80 | ((c >> 6) & 0x3f);
      out[at++] = 0x80 | (c & 0x3f);
    }
  }
  return out;
}

// what `setEncoding` and the `encoding` option accept
function __checkDecoding(enc: any): void {
  if (enc === "buffer") throw new StreamTypeError("Unknown encoding: buffer", "ERR_UNKNOWN_ENCODING");
  __checkEncoding(enc, false);
}

function __addChunk(s: Readable, st: ReadableState, chunk: any, front: boolean): void {
  if (st.flowing === true && st.length === 0 && !st.sync && s.listenerCount("data") > 0) {
    st.dataEmitted = true;
    s.emit("data", chunk);
  } else {
    st.length += st.objectMode ? 1 : __chunkLength(chunk);
    if (front) st.buffer.unshift(chunk);
    else st.buffer.push(chunk);
    if (st.needReadable) __emitReadable(s);
  }
  __maybeReadMore(s, st);
}

// a byte stream's chunk in the form its buffer holds: a string when
// the stream decodes, bytes when it does not
function __readableAddChunk(s: Readable, chunk: any, encoding: any, front: boolean): boolean {
  const st = s._readableState;
  if (st.objectMode || chunk === null || chunk === undefined) return __addAs(s, st, chunk, false, front);
  if (typeof chunk === "string") {
    __checkEncoding(encoding, false);
    return __addAs(s, st, st.decoding ? chunk : __utf8Bytes(chunk), true, front);
  }
  if (!(chunk instanceof Uint8Array)) {
    __errorOrDestroy(s, __errChunkType(chunk));
    return false;
  }
  // an unshifted chunk skips the stream's decoder, whose state belongs
  // to the bytes still arriving
  if (front && st.decoding) return __addAs(s, st, new __Utf8Decoder().decode(chunk), true, front);
  return __addAs(s, st, chunk, false, front);
}

// `decoded`: the chunk is already in the form the buffer holds
function __addAs(s: Readable, st: ReadableState, chunk: any, decoded: boolean, front: boolean): boolean {
  if (chunk === null) {
    st.reading = false;
    __onEofChunk(s, st);
  } else if (st.objectMode || (chunk !== undefined && __chunkLength(chunk) > 0)) {
    if (front) {
      if (st.endEmitted) __errorOrDestroy(s, new StreamError("stream.unshift() after end event", "ERR_STREAM_UNSHIFT_AFTER_END_EVENT"));
      else if (st.destroyed || st.errored !== null) return false;
      else __addChunk(s, st, chunk, true);
    } else if (st.ended) {
      __errorOrDestroy(s, __err("ERR_STREAM_PUSH_AFTER_EOF"));
    } else if (st.destroyed || st.errored !== null) {
      return false;
    } else {
      st.reading = false;
      if (st.decoding && !decoded) {
        const text = st.decode(chunk);
        if (text.length !== 0) __addChunk(s, st, text, false);
        else __maybeReadMore(s, st);
      } else {
        __addChunk(s, st, chunk, false);
      }
    }
  } else if (!front) {
    st.reading = false;
    __maybeReadMore(s, st);
  }
  return !st.ended && (st.length < st.highWaterMark || st.length === 0);
}

function __onEofChunk(s: Readable, st: ReadableState): void {
  if (st.ended) return;
  if (st.decoding) {
    const rest = st.decodeEnd();
    if (rest.length > 0) {
      st.buffer.push(rest);
      st.length += st.objectMode ? 1 : rest.length;
    }
  }
  st.ended = true;
  if (st.sync) {
    __emitReadable(s);
  } else {
    st.needReadable = false;
    st.emittedReadable = true;
    __emitReadableNow(s);
  }
}

// what `setEncoding` does to the chunks already buffered
function __decodeBuffered(st: ReadableState): void {
  let content = "";
  for (const data of st.buffer) content += typeof data === "string" ? data : st.decode(data);
  st.buffer = content !== "" ? [content] : [];
  st.length = content.length;
}
"#;
