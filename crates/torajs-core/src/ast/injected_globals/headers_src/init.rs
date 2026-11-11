//! The helper the `Headers` constructor converts an `init` with.

/// The helper that converts a constructor `init` as WebIDL converts
/// `HeadersInit`, the union of `sequence<sequence<ByteString>>` and
/// `record<ByteString, ByteString>` (WebIDL §3.2.24): an object whose
/// `@@iterator` GetMethod finds is a sequence, iterated with that one
/// read, and each element a sequence converted element by element as
/// it is read; any other object is a record of its enumerable own keys,
/// each key converted and its value read and converted before the next
/// key; anything that is not an object is a TypeError. A ByteString is
/// ToString of the value (a symbol throws, §7.1.17) with no code unit
/// above 0xFF. The pairs' lengths are checked by the constructor, as
/// the fill steps check them (Fetch §5.2), after the whole conversion.
pub(in super::super) const INIT_FN_SRC: &str = r#"
function __Headers_iter(obj: any, method: any): any {
  const iter: any = Reflect.apply(method, obj, []);
  if ((typeof iter !== "object" || iter === null) && typeof iter !== "function") {
    throw new TypeError("Result of the Symbol.iterator method is not an object");
  }
  return iter;
}
function __Headers_step(iter: any, next: any): any {
  const step: any = Reflect.apply(next, iter, []);
  if ((typeof step !== "object" || step === null) && typeof step !== "function") {
    throw new TypeError("Iterator result is not an object");
  }
  return step;
}
function __Headers_bytes(v: any): string {
  if (typeof v === "symbol") {
    throw new TypeError("Cannot convert a Symbol value to a string");
  }
  const s = String(v);
  for (let i = 0; i < s.length; i++) {
    if (s.charCodeAt(i) > 255) {
      throw new TypeError("Cannot convert a string with a code unit above 255 to a ByteString");
    }
  }
  return s;
}
function __Headers_seq(obj: any, what: string): any {
  if ((typeof obj !== "object" || obj === null) && typeof obj !== "function") {
    throw new TypeError(what + " is not an iterable object");
  }
  const method: any = obj[Symbol.iterator];
  if (typeof method !== "function") {
    throw new TypeError(what + " is not an iterable object");
  }
  return method;
}
function __Headers_init(init: any): string[][] {
  if ((typeof init !== "object" || init === null) && typeof init !== "function") {
    throw new TypeError("The Headers init must be a sequence of pairs or a record");
  }
  const list: string[][] = [];
  const method: any = init[Symbol.iterator];
  if (method !== undefined && method !== null) {
    if (typeof method !== "function") {
      throw new TypeError("Symbol.iterator is not a function");
    }
    const iter: any = __Headers_iter(init, method);
    const next: any = iter.next;
    while (true) {
      const step: any = __Headers_step(iter, next);
      if (step.done) {
        break;
      }
      const pair: any = step.value;
      const inner: any = __Headers_iter(pair, __Headers_seq(pair, "A header pair"));
      const innerNext: any = inner.next;
      const strs: string[] = [];
      while (true) {
        const s: any = __Headers_step(inner, innerNext);
        if (s.done) {
          break;
        }
        strs.push(__Headers_bytes(s.value));
      }
      list.push(strs);
    }
  } else {
    const keys: any[] = Reflect.ownKeys(init);
    for (let i = 0; i < keys.length; i++) {
      const key: any = keys[i];
      const desc: any = Reflect.getOwnPropertyDescriptor(init, key);
      if (desc === undefined || !desc.enumerable) {
        continue;
      }
      const name = __Headers_bytes(key);
      list.push([name, __Headers_bytes(init[key])]);
    }
  }
  return list;
}
"#;
