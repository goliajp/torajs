// the undefined cell a declared field or a read past the end holds, as the receiver of a dynamic key
class C { a!: number[]; o!: { q: number } }
const c = new C();
const keys: any[] = [0, "0", "length", "q"];
for (const k of keys) {
  try { console.log("fa", k, c.a[k]) } catch (e) { console.log("fa", k, e instanceof TypeError) }
  try { console.log("fo", k, (c.o as any)[k]) } catch (e) { console.log("fo", k, e instanceof TypeError) }
  try { c.a[k] = 1; console.log("fw", k) } catch (e) { console.log("fw", k, e instanceof TypeError) }
  try { console.log("fi", k, k in c.a) } catch (e) { console.log("fi", k, e instanceof TypeError) }
  try { console.log("fd", k, delete c.a[k]) } catch (e) { console.log("fd", k, e instanceof TypeError) }
  try { console.log("fs", k, c.a?.[k]) } catch (e) { console.log("fs", k, e instanceof TypeError) }
}
const aa: number[][] = [[1]];
const ks: string = "0";
try { console.log("oob", aa[3][ks as any]) } catch (e) { console.log("oob", e instanceof TypeError) }
const i: number = 0;
try { console.log(i in c.a) } catch (e) { console.log("in-n", e instanceof TypeError) }
try { console.log(i in aa[3]) } catch (e) { console.log("in-oob", e instanceof TypeError) }
console.log(i in aa[0], 2 in aa[0]);
