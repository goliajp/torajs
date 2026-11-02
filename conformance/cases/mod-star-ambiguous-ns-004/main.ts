// Ambiguity met below a star (§16.2.1.6.3): r.ts's own x shadows the x
// it gets through its star, and deep.ts then sees that x beside p.ts's
// x through b.ts. A local export of the namespace's own module shadows
// both stars.
import * as d from "./deep.ts";
import * as o from "./own.ts";

console.log(Object.keys(d).join(), "x" in d);
console.log(Object.keys(o).join(), o.x);
