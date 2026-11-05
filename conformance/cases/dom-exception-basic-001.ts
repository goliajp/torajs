// DOMException (WebIDL §2.8.1): a name, a message and the legacy code
// the name maps to; an Error, tagged DOMException.
const e = new DOMException("stopped", "AbortError");
console.log(e.name, e.message, e.code);
console.log(e instanceof DOMException, e instanceof Error);
console.log(Object.prototype.toString.call(e));
console.log(String(e));

const d = new DOMException();
console.log(JSON.stringify(d.name), JSON.stringify(d.message), d.code);
const m = new DOMException("only a message");
console.log(m.name, m.message, m.code);
const u = new DOMException("x", "NotARealName");
console.log(u.name, u.code);

const names: string[] = [
  "IndexSizeError",
  "NotFoundError",
  "NotSupportedError",
  "InvalidStateError",
  "SyntaxError",
  "SecurityError",
  "NetworkError",
  "QuotaExceededError",
  "TimeoutError",
  "DataCloneError",
  "TypeMismatchError",
  "InvalidAccessError",
  "EncodingError",
  "NotAllowedError",
];
for (const n of names) {
  console.log(n, new DOMException("", n).code);
}

try {
  throw new DOMException("too slow", "TimeoutError");
} catch (x: any) {
  console.log(x instanceof DOMException, x.name, x.message, x.code);
}

function raise(): void {
  throw new DOMException("gone", "NotFoundError");
}
try {
  raise();
} catch (x) {
  if (x instanceof DOMException) {
    console.log("dom", x.name, x.code);
  }
}
