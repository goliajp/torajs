// a symbol has no string conversion, wherever the init holds it
function t(label: string, f: () => string): void {
  try {
    console.log(label, f());
  } catch (e: any) {
    console.log(label, e.name);
  }
}
const sym: any = Symbol("k");
t("init", () => new URLSearchParams(sym).toString());
const rec: any = { a: Symbol("v") };
t("record value", () => new URLSearchParams(rec).toString());
const pairs: any = [["a", Symbol("v")]];
t("pair element", () => new URLSearchParams(pairs).toString());
const keyed: any = { a: "1" };
keyed[Symbol("s")] = "x";
t("enumerable symbol key", () => new URLSearchParams(keyed).toString());
const hidden: any = { a: "1" };
Object.defineProperty(hidden, Symbol("h"), { value: "x", enumerable: false });
t("hidden symbol key", () => new URLSearchParams(hidden).toString());
t("string", () => new URLSearchParams(String(sym.description)).toString());
