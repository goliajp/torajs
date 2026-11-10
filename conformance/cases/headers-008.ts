// Headers read only through the global object, then constructed with
// an init: the class it reads takes one
const G = globalThis.Headers;
console.log(new G([["k", "v"]]).get("K"));
console.log(new globalThis.Headers({ a: "1" }).get("a"));
