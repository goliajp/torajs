function* gq(...xs: number[]) { yield xs.length; yield typeof xs[0]; }
function* gb(b: bigint) { yield typeof b; yield b === undefined; }
function* gn(n: number) { yield typeof n; yield n + 1; }
{ const g: any = gq; for (const v of g("s")) console.log("rest", v); }
{ const g: any = gq; for (const v of g(1, 2)) console.log("rest", v); }
{ const g: any = gb; for (const v of g()) console.log("big", v); }
{ const g: any = gb; for (const v of g(2n)) console.log("big", v); }
{ const g: any = gn; for (const v of g("7")) console.log("num", v); }
{ const g: any = gn; for (const v of g()) console.log("num", v); }
for (const v of gq(3)) console.log("direct", v);
for (const v of gb(4n)) console.log("direct", v);
function* ga(...xs: any[]) { yield xs.length; }
function* gl(a: number, ...xs: string[]) { yield a; yield xs.length; yield typeof xs[1]; }
for (const v of ga(3, 4)) console.log("any", v);
for (const v of gl(1, "x", "y")) console.log("lead", v);
{ const g: any = gl; for (const v of g("1", 2, 3)) console.log("lead", v); }
