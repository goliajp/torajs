// One library binding named like a builtin function, reached through a
// named import and a namespace import at once, rewritten twice by the
// library: both import forms and the library's own reads see each
// value (§16.2.1.6.4), and the entry's bare `parseInt` is the global.
import * as L from "./shadow-builtin-lib-reassign-003-lib";
import { parseInt as p, toFn, toText } from "./shadow-builtin-lib-reassign-003-lib";
console.log(p("1"), L.parseInt("2"), L.use("3"), parseInt("44") + 1);
toFn();
console.log(p("5"), L.parseInt("6"), L.use("7"), parseInt("88") + 1);
toText();
console.log(typeof p, p, L.parseInt, L.use("9"), parseInt("10") + 1);
