// §13.15.2 — a write through a closure reaching a dead binding: `x op= v`
// throws at the read of x before v runs, `x = rhs` runs rhs first and a
// read of x inside rhs throws where it stands
function side(): number { console.log("side"); return 1; }
function list(): number[] { console.log("list"); return [9]; }
function report(tag: string, e: any): void { console.log(tag, e instanceof ReferenceError); }

function bump(): void { top += side(); }
try { bump(); } catch (e) { report("top", e); }
let top: number = 1;
bump();
console.log("top", top);

function local(): void {
  const grow = (): void => { arr = list().concat(arr); };
  const cat = (): void => { s += String(side()); };
  try { grow(); } catch (e) { report("local grow", e); }
  try { cat(); } catch (e) { report("local cat", e); }
  let arr: number[] = [1, 2];
  let s: string = "a";
  grow();
  cat();
  console.log("local", arr.join(","), s);
}
local();

function* gen(): Generator<string> {
  const grow = (): void => { arr = list().concat(arr); };
  const bump = (): void => { x += side(); };
  try { grow(); } catch (e) { report("gen grow", e); }
  try { bump(); } catch (e) { report("gen bump", e); }
  let arr: number[] = [1];
  let x: number = 1;
  grow();
  bump();
  yield arr.join(",") + " " + x;
}
for (const v of gen()) console.log("gen", v);

async function later(): Promise<void> {
  const grow = (): void => { arr = list().concat(arr); };
  try { grow(); } catch (e) { report("async grow", e); }
  await 0;
  let arr: number[] = [1, 2];
  grow();
  console.log("async", arr.join(","));
}

function sw(k: number): void {
  switch (k) {
    case 0: {
      const grow = (): void => { arr = list().concat(arr); };
      try { grow(); } catch (e) { report("switch grow", e); }
    }
    case 1:
      let arr: number[] = [1, 2];
      console.log("switch", arr.join(","));
  }
}
sw(0);
later();
