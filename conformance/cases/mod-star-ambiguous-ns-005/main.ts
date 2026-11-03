// a namespace import re-exported by name is a local export of its own
// binding (§16.2.1.7), so two modules doing it hand on two bindings under
// one name and the star re-export leaves that name out
import * as m from "./a.ts";

const ns: any = m;
console.log(Object.keys(m).join(), "ns" in m, ns.ns, m.p, m.q);
