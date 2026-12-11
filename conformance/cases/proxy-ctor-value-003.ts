// the %Proxy% constructor value and Proxy.revocable answer their names:
// string forms, printed forms, and the initial name past a deleted or
// redefined `name` (ECMA-262 20.2.3.5)
const P: any = Proxy;
const r: any = P.revocable;

console.log(String(P));
console.log(Function.prototype.toString.call(P));
console.log(String(P.revocable));

console.log(P);
console.log(P.revocable);
console.log([P, P.revocable]);

function show(label: string, f: () => any): void {
  try {
    console.log(label, String(f()));
  } catch (e) {
    console.log(label, "threw", (e as any).name);
  }
}
show("pa", () => String(P));
show("pb", () => `${P}`);
show("pc", () => P + "");
show("pd", () => [P].join());
show("pe", () => P.toString());
show("pf", () => P.toLocaleString());
show("pg", () => Function.prototype.toString.call(P));
show("ph", () => P.toString === Function.prototype.toString);
show("ra", () => String(r));
show("rb", () => `${r}`);
show("rc", () => r + "");
show("rd", () => [r].join());
show("re", () => r.toString());
show("rf", () => r.toLocaleString());
show("rg", () => Function.prototype.toString.call(r));
show("rh", () => r.toString === Function.prototype.toString);

console.log({ p: P, r: r });
console.log(new Map<any, any>([[1, P], [2, r]]));
console.log(new Set<any>([P, r]));
console.log("x", P, r);
console.log([[P], [r]]);
console.log(Object.getOwnPropertyDescriptor(P, "revocable"));

console.log(delete P.name, P.name === "", Object.prototype.hasOwnProperty.call(P, "name"));
console.log(String(P));
console.log(P);
Object.defineProperty(r, "name", { value: "zz" });
console.log(r.name);
console.log(String(r));
console.log(r);
P.revocable = 1;
console.log(P.revocable, String(r));
