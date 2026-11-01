// §13.15.2 / §9.1.1.1.5 — a chain of sixteen writes to one dead binding
// runs the innermost right-hand side, then throws at the innermost write
function side(): number { console.log("side"); return 1; }
function put(): void { n = n = n = n = n = n = n = n = n = n = n = n = n = n = n = n = side(); }
try { put(); } catch (e: any) { console.log("threw", e && e.constructor && e.constructor.name); }
export let n: number = 0;
console.log(n);
put();
export const x = n + 1;
