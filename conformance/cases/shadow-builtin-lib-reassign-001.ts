// A library's `function String` is a mutable binding of its module
// environment (§16.2.1.6.4 InitializeEnvironment, §10.2.11): writing
// it from inside the library changes what the library's own calls and
// the namespace object's live export read, while the entry's bare
// `String` stays the global.
import * as L from "./shadow-builtin-lib-reassign-001-lib";
console.log(L.String(1), L.callIt(2), String(3));
L.swap();
console.log(L.String(4), L.callIt(5), String(6));
