// The namespace object's own field over a library's reassigned
// `function String` is a live binding (§10.4.6.8 [[Get]] reads the
// binding), so a reflective read through the object sees the new
// function; a `const` that copied the old one keeps it, and the
// library state both functions update is one.
import * as L from "./shadow-builtin-lib-reassign-005-lib";
const ns: any = L;
console.log(L.String(1), ns.String(2), L.keep(3), Object.keys(L).join(","));
L.swap();
console.log(L.String(4), ns.String(5), L.keep(6), String(7));
console.log(typeof ns["String"], ns.String === L.keep);
