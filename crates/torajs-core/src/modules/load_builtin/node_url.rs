//! The source of the built-in `url` module, part one: `URL` and
//! `URLSearchParams` (the global classes, read through the hidden
//! bindings their injection gives a module, so `url.URL === URL`),
//! `fileURLToPath`, `pathToFileURL`, `domainToASCII`,
//! `domainToUnicode`, `format` and the default export. Part two
//! ([`super::node_url_legacy`]) has the legacy `Url`, `parse` and the
//! object form of `format`.
//!
//! The file URL conversions are the POSIX ones. `fileURLToPath` takes a
//! string or an instance of `URL`; Node also takes any other object
//! with URL fields, which here is the `ERR_INVALID_ARG_TYPE` an object
//! of no URL shape gets, and that error names an object of any class
//! `an instance of Object`: naming the class would read the argument
//! as a dynamic value, which a string or `URL` argument must not pay
//! for. `domainToASCII` and `domainToUnicode` run the
//! URL parser's host setter, as Node does: an input that is not a host
//! answers `""`. The parser does not do UTS #46 processing, so for a
//! domain that needs it (one that is not ASCII, or has a label starting
//! with `xn--`) the answer is undecided, and the two throw the
//! `TypeError` the `URL` constructor throws for such a domain, rather
//! than answer a wrong string. For that reason `format(url, { unicode:
//! true })` answers the same as without it: every URL constructed has a
//! host that needs no IDNA mapping either way.
//! Not provided: `resolve` and `resolveObject` (they throw
//! `ERR_METHOD_NOT_IMPLEMENTED`), `urlToHttpOptions`,
//! `fileURLToPathBuffer`, `URLPattern` and the `windows` option of the
//! two file URL conversions (`windows: true` throws
//! `ERR_METHOD_NOT_IMPLEMENTED`).

pub(super) const SRC: &str = r#"
// the global classes, under module names that leave the program's own
// reads of the global names alone
const __url_URL = __URL;
const __url_URLSearchParams = __URLSearchParams;
export { __url_URL as URL, __url_URLSearchParams as URLSearchParams };

// Node's coded errors carry `code` and print as `Name [CODE]: message`
class __UrlCodedError extends Error {
  code: string;
  constructor(message: string, code: string) {
    super(message);
    this.code = code;
  }
  toString(): string {
    return this.name + " [" + this.code + "]: " + this.message;
  }
}

class CodedTypeError extends TypeError {
  code: string;
  constructor(message: string, code: string) {
    super(message);
    this.code = code;
  }
  toString(): string {
    return this.name + " [" + this.code + "]: " + this.message;
  }
}

// how Node names a value of a type it did not expect, read off the
// value's static type: an object of any class is named as an `Object`
function __url_received<T>(v: T): string {
  if (v === null) return " Received null";
  if (v === undefined) return " Received undefined";
  if (typeof v === "number" || typeof v === "boolean" || typeof v === "bigint")
    return " Received type " + typeof v + " (" + String(v) + ")";
  return " Received an instance of Object";
}

// the same for a dynamic value, which names an object's class
function __url_received_any(v: any): string {
  if (typeof v === "function") return " Received function " + v.name;
  if (typeof v === "object" && v !== null) {
    // the class through `constructor`, which a null-prototype object
    // does not have. Read twice, as Node does, and never held: a
    // `constructor` value bound to a name may be a builtin's, which
    // reaches its prototype, and every builtin method call in the
    // program would then have to allow for a patched one
    if (v.constructor === undefined) return " Received [Object: null prototype]";
    return " Received an instance of " + v.constructor.name;
  }
  if (typeof v === "string") {
    const text: string = String(v);
    const shown = text.length > 25 ? text.slice(0, 25) + "..." : text;
    return " Received type string ('" + shown + "')";
  }
  return __url_received(v);
}

function __url_not_implemented(what: string): __UrlCodedError {
  return new __UrlCodedError("The " + what + " method is not implemented", "ERR_METHOD_NOT_IMPLEMENTED");
}

function __url_posix_only(windows: boolean | undefined, what: string): void {
  if (windows === true) throw __url_not_implemented(what + " with the windows option");
}

// the href of a file URL as a POSIX path
function __url_file_path(href: string): string {
  if (__torajs_url_part(href, 0) !== "file:")
    throw new CodedTypeError("The URL must be of scheme file", "ERR_INVALID_URL_SCHEME");
  if (__torajs_url_part(href, 4) !== "")
    throw new CodedTypeError(
      'File URL host must be "localhost" or empty on ' + process.platform,
      "ERR_INVALID_FILE_URL_HOST",
    );
  const pathname = __torajs_url_part(href, 6);
  for (let n = 0; n < pathname.length; n++) {
    if (pathname[n] === "%" && pathname[n + 1] === "2" && (pathname.charCodeAt(n + 2) | 0x20) === 102)
      throw new CodedTypeError("File URL path must not include encoded / characters", "ERR_INVALID_FILE_URL_PATH");
  }
  return pathname.includes("%") ? decodeURIComponent(pathname) : pathname;
}

export function fileURLToPath<T>(path: T, options?: { windows?: boolean }): string {
  __url_posix_only(options === undefined ? undefined : options.windows, "fileURLToPath");
  if (typeof path === "string") {
    const href = __torajs_url_parse(path, "", 0);
    if (href === "") throw new CodedTypeError("Invalid URL", "ERR_INVALID_URL");
    return __url_file_path(href);
  }
  if (path instanceof __url_URL) return __url_file_path(path.href);
  throw new CodedTypeError(
    'The "path" argument must be of type string or an instance of URL.' + __url_received(path),
    "ERR_INVALID_ARG_TYPE",
  );
}

// `path.posix.resolve(path)`: against the working directory, with `.`
// and `..` segments and repeated slashes gone
function __url_resolve(path: string): string {
  const full = path.charCodeAt(0) === 47 ? path : process.cwd() + "/" + path;
  const out: string[] = [];
  let start = 0;
  while (start <= full.length) {
    let end = full.indexOf("/", start);
    if (end < 0) end = full.length;
    const seg = full.slice(start, end);
    start = end + 1;
    if (seg === "" || seg === ".") continue;
    if (seg === "..") out.pop();
    else out.push(seg);
  }
  return "/" + out.join("/");
}

// the path code points a file URL's path keeps unescaped beyond what
// encodeURIComponent keeps; `~` it escapes
const __url_path_kept: string[] = ["$", "&", "+", ",", "/", ":", ";", "=", "@"];

export function pathToFileURL(path: string, options?: { windows?: boolean }) {
  if (typeof path !== "string")
    throw new CodedTypeError('The "path" argument must be of type string.' + __url_received(path), "ERR_INVALID_ARG_TYPE");
  __url_posix_only(options === undefined ? undefined : options.windows, "pathToFileURL");
  let resolved = __url_resolve(path);
  // resolve drops a trailing slash
  if (path.charCodeAt(path.length - 1) === 47 && !resolved.endsWith("/")) resolved += "/";
  let out = encodeURIComponent(resolved.toWellFormed()).replaceAll("~", "%7E");
  for (const c of __url_path_kept) out = out.replaceAll(encodeURIComponent(c), c);
  return new __url_URL("file://" + out);
}

// the URL parser's host setter on a special URL: the same host from
// two different ones, or no host at all
function __url_domain(args: string[]): string {
  if (args.length < 1) throw new CodedTypeError('The "domain" argument must be specified', "ERR_MISSING_ARGS");
  const domain = "" + args[0];
  if (domain === "") return "";
  const a = __torajs_url_part(__torajs_url_set("ws://a/", 4, domain), 4);
  const b = __torajs_url_part(__torajs_url_set("ws://b/", 4, domain), 4);
  return a === b ? a : "";
}

export function domainToASCII(...domain: string[]): string {
  return __url_domain(domain);
}

export function domainToUnicode(...domain: string[]): string {
  return __url_domain(domain);
}

// WHATWG `format(url, options)`: the URL's href without the parts the
// options leave out
function __url_format_url(url: any, options: any): string {
  let fragment = true;
  let search = true;
  let auth = true;
  if (options !== undefined && options !== null) {
    if (typeof options !== "object")
      throw new CodedTypeError('The "options" argument must be of type object.' + __url_received_any(options), "ERR_INVALID_ARG_TYPE");
    if (options.fragment != null) fragment = Boolean(options.fragment);
    if (options.search != null) search = Boolean(options.search);
    if (options.auth != null) auth = Boolean(options.auth);
  }
  let href: string = url.href;
  if (!fragment) href = __torajs_url_set(href, 8, "");
  if (!search) href = __torajs_url_set(href, 7, "");
  if (!auth) href = __torajs_url_set(__torajs_url_set(href, 1, ""), 2, "");
  return href;
}

export function format(urlObject: any, options?: any): string {
  if (typeof urlObject === "string") return __url_format_object(parse(urlObject));
  if (typeof urlObject !== "object" || urlObject === null)
    throw new CodedTypeError(
      'The "urlObject" argument must be one of type object or string.' + __url_received_any(urlObject),
      "ERR_INVALID_ARG_TYPE",
    );
  if (urlObject instanceof __url_URL) return __url_format_url(urlObject, options);
  return __url_format_object(urlObject);
}

export function resolve(from: string, to: string): string {
  throw __url_not_implemented("resolve");
}

export function resolveObject(from: any, to: any): any {
  throw __url_not_implemented("resolveObject");
}
"#;

/// The default export, after part two.
pub(super) const DEFAULT_SRC: &str = r#"
const __url = {
  URL: __url_URL,
  URLSearchParams: __url_URLSearchParams,
  Url,
  domainToASCII,
  domainToUnicode,
  fileURLToPath,
  format,
  parse,
  pathToFileURL,
  resolve,
  resolveObject,
};

export default __url;
"#;
