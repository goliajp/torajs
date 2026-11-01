// §13.15.2 — a chain of sixteen writes to one dead binding through a
// closure runs the innermost right-hand side, then throws at the
// innermost write; once the binding is live every write stores
function side(): number { console.log("side"); return 1; }
function report(tag: string, e: any): void { console.log(tag, e instanceof ReferenceError); }

function f(): void {
  const a = (): void => { x = x = x = x = x = x = x = x = x = x = x = x = x = x = x = x = side(); };
  try { a(); } catch (e) { report("f", e); }
  let x: number = 0;
  a();
  console.log("f", x);
}
f();

function* g(): Generator<number> {
  const a = (): void => { x = x = x = x = x = x = x = x = x = x = x = x = x = x = x = x = side() + 1; };
  try { a(); } catch (e) { report("g", e); }
  let x: number = 0;
  a();
  yield x;
}
for (const v of g()) console.log("g", v);

function sw(k: number): void {
  switch (k) {
    case 0: {
      const a = (): void => { x = x = x = x = x = x = x = x = x = x = x = x = x = x = x = x = side() + 2; };
      try { a(); } catch (e) { report("sw", e); }
    }
    case 1:
      let x: number = 0;
      console.log("sw", x);
  }
}
sw(0);
