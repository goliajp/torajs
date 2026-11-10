//! The source of the built-in `path` module: Node's `path.posix`
//! (sep, delimiter, basename, dirname, extname, join, normalize,
//! isAbsolute, resolve, relative, parse, format, toNamespacedPath),
//! written in TypeScript and compiled with the program that imports it.
//! The default export and `posix` are the module object itself, as
//! `path.posix === path` on a POSIX host; `win32` is not provided.

pub(super) const SRC: &str = r#"export interface ParsedPath {
  root: string;
  dir: string;
  base: string;
  ext: string;
  name: string;
}

export interface FormatInputPathObject {
  root?: string;
  dir?: string;
  base?: string;
  ext?: string;
  name?: string;
}

export interface PlatformPath {
  sep: string;
  delimiter: string;
  basename(path: string, suffix?: string): string;
  dirname(path: string): string;
  extname(path: string): string;
  join: (...paths: string[]) => string;
  normalize(path: string): string;
  isAbsolute(path: string): boolean;
  resolve: (...paths: string[]) => string;
  relative(from: string, to: string): string;
  parse(path: string): ParsedPath;
  format(pathObject: FormatInputPathObject): string;
  toNamespacedPath(path: string): string;
  posix: PlatformPath;
}

export const sep: string = "/";
export const delimiter: string = ":";

// the segments of `path` with `.` and empty ones dropped and each `..`
// folded into the segment before it; a `..` with nothing left to fold
// stays only when the path may climb above where it starts
function __normalize_segments(path: string, aboveRoot: boolean): string {
  const out: string[] = [];
  for (const seg of path.split("/")) {
    if (seg === "" || seg === ".") continue;
    if (seg === "..") {
      if (out.length > 0 && out[out.length - 1] !== "..") out.pop();
      else if (aboveRoot) out.push("..");
      continue;
    }
    out.push(seg);
  }
  return out.join("/");
}

export function normalize(path: string): string {
  if (path.length === 0) return ".";
  const absolute = path.charCodeAt(0) === 47;
  const trailing = path.charCodeAt(path.length - 1) === 47;
  let out = __normalize_segments(path, !absolute);
  if (out.length === 0) {
    if (absolute) return "/";
    return trailing ? "./" : ".";
  }
  if (trailing) out += "/";
  return absolute ? "/" + out : out;
}

export function isAbsolute(path: string): boolean {
  return path.length > 0 && path.charCodeAt(0) === 47;
}

export function join(...paths: string[]): string {
  let joined = "";
  for (const p of paths) {
    if (p.length === 0) continue;
    joined = joined.length === 0 ? p : joined + "/" + p;
  }
  return joined.length === 0 ? "." : normalize(joined);
}

export function resolve(...paths: string[]): string {
  let resolved = "";
  let absolute = false;
  for (let i = paths.length - 1; i >= -1 && !absolute; i--) {
    const p = i >= 0 ? paths[i] : process.cwd();
    if (p.length === 0) continue;
    resolved = p + "/" + resolved;
    absolute = p.charCodeAt(0) === 47;
  }
  const out = __normalize_segments(resolved, !absolute);
  if (absolute) return "/" + out;
  return out.length > 0 ? out : ".";
}

export function relative(from: string, to: string): string {
  if (from === to) return "";
  const a = resolve(from);
  const b = resolve(to);
  if (a === b) return "";
  // both are absolute and normalized: no empty segment but the root's
  const fromSegs = a === "/" ? [] : a.slice(1).split("/");
  const toSegs = b === "/" ? [] : b.slice(1).split("/");
  let common = 0;
  while (
    common < fromSegs.length &&
    common < toSegs.length &&
    fromSegs[common] === toSegs[common]
  ) {
    common++;
  }
  const parts: string[] = [];
  for (let i = common; i < fromSegs.length; i++) parts.push("..");
  for (let i = common; i < toSegs.length; i++) parts.push(toSegs[i]);
  return parts.join("/");
}

export function toNamespacedPath(path: string): string {
  return path;
}

export function dirname(path: string): string {
  if (path.length === 0) return ".";
  const rooted = path.charCodeAt(0) === 47;
  // the end of the last segment's parent, scanning back past the
  // trailing slashes and then the last segment itself
  let end = -1;
  let inTrailing = true;
  for (let i = path.length - 1; i >= 1; i--) {
    if (path.charCodeAt(i) === 47) {
      if (!inTrailing) {
        end = i;
        break;
      }
    } else {
      inTrailing = false;
    }
  }
  if (end === -1) return rooted ? "/" : ".";
  if (rooted && end === 1) return "//";
  return path.slice(0, end);
}

export function basename(path: string, suffix?: string): string {
  let start = 0;
  let end = -1;
  let inTrailing = true;
  if (suffix !== undefined && suffix.length > 0 && suffix.length <= path.length) {
    if (suffix === path) return "";
    // `next` walks the suffix backwards over the segment's characters;
    // -1 once it is fully matched or has failed
    let next = suffix.length - 1;
    let segEnd = -1;
    for (let i = path.length - 1; i >= 0; i--) {
      const c = path.charCodeAt(i);
      if (c === 47) {
        if (!inTrailing) {
          start = i + 1;
          break;
        }
        continue;
      }
      if (segEnd === -1) {
        inTrailing = false;
        segEnd = i + 1;
      }
      if (next >= 0) {
        if (c === suffix.charCodeAt(next)) {
          next--;
          if (next === -1) end = i;
        } else {
          next = -1;
          end = segEnd;
        }
      }
    }
    if (start === end) end = segEnd;
    else if (end === -1) end = path.length;
    return path.slice(start, end);
  }
  for (let i = path.length - 1; i >= 0; i--) {
    if (path.charCodeAt(i) === 47) {
      if (!inTrailing) {
        start = i + 1;
        break;
      }
    } else if (end === -1) {
      inTrailing = false;
      end = i + 1;
    }
  }
  if (end === -1) return "";
  return path.slice(start, end);
}

// where the extension of the segment [segStart, end) starts, or -1 when
// it has none: a dot that is not the segment's first character, and
// the segment is not `..`. Node tells `..` by its dots sitting at
// `partStart + 1`, and `parse` passes 0 for a segment right after the
// root, so there `/..` keeps the extension `.`
function __ext_start(path: string, segStart: number, end: number, partStart: number): number {
  let dot = -1;
  // whether a non-dot character precedes the last dot
  let named = false;
  for (let i = end - 1; i >= segStart; i--) {
    if (path.charCodeAt(i) === 46) {
      if (dot === -1) dot = i;
    } else if (dot !== -1) {
      named = true;
      break;
    }
  }
  if (dot === -1) return -1;
  if (named) return dot;
  // only dots before the last one: `.x`, `..`, `...`
  if (dot === segStart) return -1;
  if (dot === end - 1 && dot === partStart + 1) return -1;
  return dot;
}

// the last segment of `path` (`from` onward) without its trailing
// slashes: [start, end), end -1 when there is none
function __last_segment(path: string, from: number): number[] {
  let start = from;
  let end = -1;
  for (let i = path.length - 1; i >= from; i--) {
    if (path.charCodeAt(i) === 47) {
      if (end !== -1) {
        start = i + 1;
        break;
      }
    } else if (end === -1) {
      end = i + 1;
    }
  }
  return [start, end];
}

export function extname(path: string): string {
  const seg = __last_segment(path, 0);
  if (seg[1] === -1) return "";
  const dot = __ext_start(path, seg[0], seg[1], seg[0]);
  return dot === -1 ? "" : path.slice(dot, seg[1]);
}

export function parse(path: string): ParsedPath {
  const ret: ParsedPath = { root: "", dir: "", base: "", ext: "", name: "" };
  if (path.length === 0) return ret;
  const absolute = path.charCodeAt(0) === 47;
  if (absolute) ret.root = "/";
  const seg = __last_segment(path, absolute ? 1 : 0);
  const segStart = seg[0];
  const end = seg[1];
  // whether a slash other than the root precedes the last segment
  const nested = segStart > (absolute ? 1 : 0);
  if (end !== -1) {
    const dot = __ext_start(path, segStart, end, nested ? segStart : 0);
    ret.base = path.slice(segStart, end);
    if (dot === -1) {
      ret.name = ret.base;
    } else {
      ret.name = path.slice(segStart, dot);
      ret.ext = path.slice(dot, end);
    }
  }
  if (nested) ret.dir = path.slice(0, segStart - 1);
  else if (absolute) ret.dir = "/";
  return ret;
}

export function format(pathObject: FormatInputPathObject): string {
  const root = pathObject.root ?? "";
  const dir = pathObject.dir || root;
  let base = pathObject.base || "";
  if (base.length === 0) {
    const ext = pathObject.ext || "";
    base = (pathObject.name || "") + (ext.length > 0 && ext.charCodeAt(0) !== 46 ? "." + ext : ext);
  }
  if (dir.length === 0) return base;
  return dir === root ? dir + base : dir + "/" + base;
}

const __path: PlatformPath = {
  sep,
  delimiter,
  basename,
  dirname,
  extname,
  join,
  normalize,
  isAbsolute,
  resolve,
  relative,
  parse,
  format,
  toNamespacedPath,
  get posix(): PlatformPath {
    return __path;
  },
};

export { __path as posix };
export default __path;
"#;
