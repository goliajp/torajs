// a function whose only raise is a coercing global over an object
// (or a Symbol for Symbol()): the raise reaches the caller's catch

const bad = {
  toString(): string { throw new RangeError("toString"); },
  valueOf(): number { throw new RangeError("valueOf"); },
};

function pi(x: any): number { parseInt(x); return 1; }
function piRadix(x: any): number { parseInt("10", x); return 1; }
function pf(x: any): number { parseFloat(x); return 1; }
function nn(x: any): number { isNaN(x); return 1; }
function fi(x: any): number { isFinite(x); return 1; }
function es(x: any): number { escape(x); return 1; }
function ue(x: any): number { unescape(x); return 1; }
function sy(x: any): number { Symbol(x); return 1; }
function sySym(x: symbol): number { Symbol(x as any); return 1; }

const cases: [string, (x: any) => number][] = [
  ["parseInt", pi],
  ["parseInt radix", piRadix],
  ["parseFloat", pf],
  ["isNaN", nn],
  ["isFinite", fi],
  ["escape", es],
  ["unescape", ue],
  ["Symbol", sy],
];
for (const [name, f] of cases) {
  try {
    f(bad);
    console.log(name, "no throw");
  } catch (e) {
    console.log(name, e instanceof RangeError);
  }
}

try { pi(bad); console.log("no throw"); } catch (e) { console.log("direct", e instanceof RangeError); }
try { sy(bad); console.log("no throw"); } catch (e) { console.log("direct", e instanceof RangeError); }
try { piRadix(bad); console.log("no throw"); } catch (e) { console.log("direct piRadix", e instanceof RangeError); }
try { pf(bad); console.log("no throw"); } catch (e) { console.log("direct pf", e instanceof RangeError); }
try { nn(bad); console.log("no throw"); } catch (e) { console.log("direct nn", e instanceof RangeError); }
try { fi(bad); console.log("no throw"); } catch (e) { console.log("direct fi", e instanceof RangeError); }
try { es(bad); console.log("no throw"); } catch (e) { console.log("direct es", e instanceof RangeError); }
try { ue(bad); console.log("no throw"); } catch (e) { console.log("direct ue", e instanceof RangeError); }
try { sySym(Symbol("s")); console.log("no throw"); } catch (e) { console.log("symbol", e instanceof TypeError); }
console.log(pi("12"), nn(3), sy("ok"));
console.log("end");
