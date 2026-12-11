function show(label: string, f: () => unknown): void {
  try {
    console.log(label, f());
  } catch (e: any) {
    console.log(label, "THROW", e && e.name);
  }
}
const O: any = Object;

show("any:create-null", () => Object.getPrototypeOf(O.create(null)) === null);
show("any:create-proto", () => O.create({ a: 1 }).a);
show("any:create-props", () => O.create(null, { x: { value: 7, enumerable: true } }).x);
show("any:defineProperty", () => { const o: any = {}; O.defineProperty(o, "x", { value: 3 }); return o.x; });
show("any:defineProperty-ret", () => { const o: any = {}; return O.defineProperty(o, "x", { value: 3 }) === o; });
show("any:defineProperties", () => { const o: any = {}; O.defineProperties(o, { a: { value: 1 }, b: { value: 2 } }); return o.a + o.b; });
show("any:gopds", () => JSON.stringify(O.getOwnPropertyDescriptors({ a: 1 })));
show("any:create-bad", () => O.create(1));
show("any:defineProperty-bad", () => O.defineProperty(1, "x", {}));
show("any:computed", () => { const k = "create"; return Object.getPrototypeOf(O[k](null)) === null; });
show("fn:create.call", () => Object.getPrototypeOf(Object.create.call(null, null)) === null);
show("fn:create.apply", () => (Object.create.apply(undefined, [{ a: 1 }]) as any).a);
show("fn:defineProperty.call", () => { const o: any = {}; Object.defineProperty.call(null, o, "x", { value: 3 }); return o.x; });
show("fn:defineProperty.apply", () => { const o: any = {}; Object.defineProperty.apply(null, [o, "x", { value: 4 }]); return o.x; });
show("fn:defineProperties.call", () => { const o: any = {}; Object.defineProperties.call(null, o, { a: { value: 1 } }); return o.a; });
show("fn:gopds.call", () => JSON.stringify(Object.getOwnPropertyDescriptors.call(null, { a: 1 })));
show("fn:create.bind", () => { const b = Object.create.bind(null, null); return Object.getPrototypeOf(b()) === null; });
show("fn:defineProperty.bind", () => { const o: any = {}; const b = Object.defineProperty.bind(null, o); b("x", { value: 5 }); return o.x; });
show("fn:Reflect.apply", () => { const o: any = {}; Reflect.apply(Object.defineProperty, undefined, [o, "x", { value: 6 }]); return o.x; });
show("value:map-gopds", () => JSON.stringify([{ a: 1 }, { b: 2 }].map(Object.getOwnPropertyDescriptors)));
show("value:map-create", () => [null, {}].map((p) => p).map(Object.create as any).map((o) => Object.getPrototypeOf(o) === null).join(","));
show("value:destructure", () => { const { create, defineProperty } = Object; const o: any = create(null); defineProperty(o, "x", { value: 1 }); return o.x; });
show("value:destructure-dps", () => { const { defineProperties, getOwnPropertyDescriptors } = Object; const o: any = {}; defineProperties(o, { a: { value: 1, enumerable: true } }); return JSON.stringify(getOwnPropertyDescriptors(o)); });
show("value:pass-fn", () => { function use(f: (o: object | null) => any) { return Object.getPrototypeOf(f(null)) === null; } return use(Object.create); });
show("value:array-of-fns", () => { const fs = [Object.create, Object.defineProperty]; const o: any = fs[0](null); (fs[1] as any)(o, "x", { value: 2 }); return o.x; });
show("value:ternary", () => { const f = Date.now() > 0 ? Object.create : Object.assign; return Object.getPrototypeOf((f as any)(null)) === null; });
show("value:let-alias", () => { let f: any = Object.defineProperty; const o: any = {}; f(o, "x", { value: 8 }); f = null; return o.x; });
