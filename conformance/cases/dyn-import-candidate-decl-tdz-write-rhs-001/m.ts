// §13.15.2 / §9.1.1.1.5 — `x = rhs` on a dead binding runs rhs, then
// throws at the write; a read of x inside rhs throws where it stands
function side(): number[] { console.log("side"); return [9]; }
function first(): number { console.log("first"); return 5; }
function grow(): void { arr = side().concat(arr); }
function put(): void { n = first(); }
try { grow(); } catch (e: any) { console.log("threw", e && e.constructor && e.constructor.name); }
try { put(); } catch (e: any) { console.log("threw", e && e.constructor && e.constructor.name); }
export let arr: number[] = [1, 2];
export let n: number = 1;
console.log(n);
grow();
put();
console.log(arr.join(","), n);
export const x = arr.length + n;
