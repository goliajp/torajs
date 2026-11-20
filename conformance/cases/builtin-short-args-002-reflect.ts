// Fewer arguments than a two- or three-operand builtin reads: the
// missing ones are undefined, but an optional receiver or newTarget
// keeps its own default (the target).
const o: any = { undefined: 7, k: 1 }
try { console.log(Object.getOwnPropertyDescriptor(o)) } catch (e) { console.log("getOwnPropertyDescriptor threw", (e as any).name) }
try { console.log(Reflect.setPrototypeOf(o)) } catch (e) { console.log("Reflect.setPrototypeOf threw", (e as any).name) }
try { console.log(Object.defineProperty(o, "p")) } catch (e) { console.log("defineProperty threw", (e as any).name) }
try { console.log(Reflect.defineProperty(o, "p")) } catch (e) { console.log("Reflect.defineProperty threw", (e as any).name) }
const t: any = {}
try { console.log("Reflect.set", Reflect.set(t, "k"), "k" in t, t.k) } catch (e) { console.log("Reflect.set threw", (e as any).name) }
try { console.log(Reflect.apply(function () { return 1 })) } catch (e) { console.log("Reflect.apply threw", (e as any).name) }
try { console.log("Reflect.get", Reflect.get(o)) } catch (e) { console.log("Reflect.get threw", (e as any).name) }
try { console.log(Reflect.getOwnPropertyDescriptor(o)) } catch (e) { console.log("Reflect.getOwnPropertyDescriptor threw", (e as any).name) }
const d: any = { undefined: 1, x: 2 }
try { console.log("Reflect.deleteProperty", Reflect.deleteProperty(d), Object.keys(d).join(",")) } catch (e) { console.log("Reflect.deleteProperty threw", (e as any).name) }
class C { n: number; constructor() { this.n = 3 } }
try { console.log(Reflect.construct(C)) } catch (e) { console.log("Reflect.construct threw", (e as any).name) }
console.log("construct with args", (Reflect.construct(C, []) as any).n)
