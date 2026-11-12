// a dead-zone read in a generic body raises in every specialization, as
// in a plain function (§8.1.1.1); a builtin of the same name is not what
// it reads
function f<T>(x: T): void {
  console.log(typeof Math, x);
  const Math = 5;
}
try { f<number>(1); } catch (e) { console.log("generic number", (e as any).name); }
try { f<string>("s"); } catch (e) { console.log("generic string", (e as any).name); }
function g(x: number): void {
  console.log(typeof Math, x);
  const Math = 5;
}
try { g(1); } catch (e) { console.log("plain", (e as any).name); }
function h<T>(x: T): void {
  console.log(undefined, x);
  const undefined = 3;
}
try { h<number>(1); } catch (e) { console.log("generic undefined", (e as any).name); }
