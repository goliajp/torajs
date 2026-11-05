// DOMException (WebIDL §2.8.1, §3.7.3): an instance enumerates no
// property of its own (`name` and `message` are not enumerable); the 25
// legacy code constants are on the interface object and its prototype
const e = new DOMException("m", "AbortError");
console.log(JSON.stringify(Object.keys(e)));
console.log(e.name, e.message, e.code, String(e));
const named: any = new DOMException("x", "NotFoundError");
console.log(named.name, named.code, JSON.stringify(Object.keys(named)));
console.log(
  DOMException.INDEX_SIZE_ERR,
  DOMException.DOMSTRING_SIZE_ERR,
  DOMException.HIERARCHY_REQUEST_ERR,
  DOMException.WRONG_DOCUMENT_ERR,
  DOMException.INVALID_CHARACTER_ERR,
  DOMException.NO_DATA_ALLOWED_ERR,
  DOMException.NO_MODIFICATION_ALLOWED_ERR,
  DOMException.NOT_FOUND_ERR,
  DOMException.NOT_SUPPORTED_ERR,
  DOMException.INUSE_ATTRIBUTE_ERR,
  DOMException.INVALID_STATE_ERR,
  DOMException.SYNTAX_ERR,
  DOMException.INVALID_MODIFICATION_ERR,
);
console.log(
  DOMException.NAMESPACE_ERR,
  DOMException.INVALID_ACCESS_ERR,
  DOMException.VALIDATION_ERR,
  DOMException.TYPE_MISMATCH_ERR,
  DOMException.SECURITY_ERR,
  DOMException.NETWORK_ERR,
  DOMException.ABORT_ERR,
  DOMException.URL_MISMATCH_ERR,
  DOMException.QUOTA_EXCEEDED_ERR,
  DOMException.TIMEOUT_ERR,
  DOMException.INVALID_NODE_TYPE_ERR,
  DOMException.DATA_CLONE_ERR,
);
console.log(e.ABORT_ERR, e.code === e.ABORT_ERR, e.DATA_CLONE_ERR);
try {
  throw new DOMException("too slow", "TimeoutError");
} catch (x: any) {
  console.log(x.name, x.code === DOMException.TIMEOUT_ERR, JSON.stringify(Object.keys(x)));
}
// each constant is a read-only enumerable data property of the class and
// of its prototype
console.log(JSON.stringify(Object.getOwnPropertyDescriptor(DOMException, "ABORT_ERR")));
console.log(JSON.stringify(Object.getOwnPropertyDescriptor(DOMException.prototype, "ABORT_ERR")));
console.log(Object.keys(DOMException).length);
const seen = Object.keys(DOMException.prototype);
console.log(seen.filter((k) => k.endsWith("_ERR")).join(","));
console.log(seen.includes("code"));
const own: string[] = [];
for (const k in DOMException) own.push(k);
console.log(own.length);
