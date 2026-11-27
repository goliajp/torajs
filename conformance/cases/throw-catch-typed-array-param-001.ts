// A catch parameter written with an array type binds the thrown array
// itself, so a write through the parameter shows through the thrower's
// binding.
const xs = [10, 20, 30];
let keep: number[] = [];
try { throw xs; } catch (e: number[]) { keep = e; e.push(40); }
console.log(xs.length, keep.length, keep === xs);

const ss = ["a"];
try { throw ss; } catch (e: string[]) { e.push("b"); console.log(e === ss); }
console.log(ss.length, ss[1]);

const anys: any[] = [1, "x"];
try { throw anys; } catch (e: any[]) { e.push(true); }
console.log(anys.length);
