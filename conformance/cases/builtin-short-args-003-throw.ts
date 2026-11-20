// Padded to undefined, these builtins throw at run time: ToObject on an
// undefined target (§20.1.2.1, §20.1.2.3) and on undefined items
// (§23.1.2.1).
try { console.log(Object.assign()) } catch (e) { console.log("assign threw", (e as any).name, e instanceof TypeError) }
try { console.log(Array.from()) } catch (e) { console.log("Array.from threw", (e as any).name, e instanceof TypeError) }
try { console.log(Object.defineProperties({})) } catch (e) { console.log("defineProperties threw", (e as any).name, e instanceof TypeError) }
const tgt: any = { a: 1 }
console.log(Object.assign(tgt, { b: 2 }).b, Array.from([1, 2]).length, Object.keys(Object.defineProperties({}, {})).length)
