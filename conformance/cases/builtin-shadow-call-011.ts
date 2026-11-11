// A library's own `URL` / `TextEncoder` lives in its module
// environment; the entry's bare names are the globals.
import * as L from "./builtin-shadow-call-011-lib";
console.log(new L.URL("x").pathname);
console.log(new URL("http://a/b").pathname);
console.log(new L.TextEncoder().encode("q"));
console.log(new TextEncoder().encode("q").length);
