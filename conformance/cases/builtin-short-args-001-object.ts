// A namespace builtin called with fewer arguments than it reads sees
// the missing ones as undefined (ECMA-262 chapter 18).
try { console.log(Object.getPrototypeOf()) } catch (e) { console.log("getPrototypeOf threw", (e as any).name) }
try { console.log("isFrozen", Object.isFrozen()) } catch (e) { console.log("isFrozen threw", (e as any).name) }
try { console.log("isSealed", Object.isSealed()) } catch (e) { console.log("isSealed threw", (e as any).name) }
try { console.log("isExtensible", Object.isExtensible()) } catch (e) { console.log("isExtensible threw", (e as any).name) }
try { console.log("freeze", Object.freeze()) } catch (e) { console.log("freeze threw", (e as any).name) }
try { console.log("seal", Object.seal()) } catch (e) { console.log("seal threw", (e as any).name) }
try { console.log("preventExtensions", Object.preventExtensions()) } catch (e) { console.log("preventExtensions threw", (e as any).name) }
try { console.log(Object.getOwnPropertySymbols()) } catch (e) { console.log("getOwnPropertySymbols threw", (e as any).name) }
try { console.log(Object.fromEntries()) } catch (e) { console.log("fromEntries threw", (e as any).name) }
try { console.log(Reflect.isExtensible()) } catch (e) { console.log("Reflect.isExtensible threw", (e as any).name) }
try { console.log("stringify", JSON.stringify()) } catch (e) { console.log("stringify threw", (e as any).name) }
try { console.log(Object.create()) } catch (e) { console.log("create threw", (e as any).name) }
try { console.log(Object.getOwnPropertyNames()) } catch (e) { console.log("getOwnPropertyNames threw", (e as any).name) }
try { console.log(Object.getOwnPropertyDescriptors()) } catch (e) { console.log("getOwnPropertyDescriptors threw", (e as any).name) }
try { console.log(Reflect.ownKeys()) } catch (e) { console.log("Reflect.ownKeys threw", (e as any).name) }
try { console.log(Reflect.getPrototypeOf()) } catch (e) { console.log("Reflect.getPrototypeOf threw", (e as any).name) }
// a call that passes every argument is unchanged
const o = { a: 1 }
console.log(Object.isFrozen(Object.freeze(o)), JSON.stringify(o), Object.getOwnPropertyNames(o).length)
