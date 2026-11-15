// A reaction handler whose body reads `this` and whose number faces
// are f64 runs through the promise bits adapter; the job still calls
// it with an undefined `this` and the settled value as its argument
// (§27.2.2.1 NewPromiseReactionJob). The value is the handler's first
// parameter after its receiver, so it shares the settled value's width.
function G(this: any, v: number): number { console.log("then-only", typeof this, v); return v * 2; }
Promise.resolve(1.5).then(G).then((x) => console.log("after-only", x));
function K(this: any, e: any): number { console.log("catch", typeof this, e); return 3.5; }
function F(this: any, v: number): number { console.log("then", typeof this, v); return v + 0.25; }
function E(this: any, e: any): number { console.log("catch-error", typeof this, e.message); return 0.5; }
function via(p: Promise<number>, h: (v: number) => number): Promise<number> { return p.then(h); }
Promise.reject(5).catch(K).then((x) => console.log("after-catch", x));
Promise.resolve(1.5).then(F).then((x) => console.log("after-then", x));
Promise.reject(new Error("boom")).catch(E).then((x) => console.log("after-error", x));
via(Promise.resolve(2.5), F).then((x) => console.log("after-via", x));
