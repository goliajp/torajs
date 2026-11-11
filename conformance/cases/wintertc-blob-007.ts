// structuredClone of a Blob and a File (File API §3.4, §4.3: both are
// serializable): a new Blob with the same bytes and type, a File with the
// same name and lastModified too; a reference met twice clones once, and
// an instance of a subclass comes back as the interface.
// The .expected follows the spec where bun 1.4.4 does not: bun adds
// ";charset=utf-8" to the type of a blob built from a string (File API
// §3.1 step 3 keeps the type given).
const b = new Blob(["hello"], { type: "text/plain" });
const f = new File(["abc"], "a.txt", { type: "x/y", lastModified: 42 });
const c = structuredClone(b);
console.log(c instanceof Blob, c instanceof File, c === b, c.size, c.type, await c.text());
const g = structuredClone(f);
console.log(g instanceof File, g === f, g.name, g.lastModified, g.size, g.type, await g.text());
const both = structuredClone({ b, f, again: b, list: [f] });
console.log(both.b === both.again, both.b === b, both.list[0] === both.f, both.f instanceof File);
class Sub extends Blob {}
const s = structuredClone(new Sub(["zz"]));
console.log(s instanceof Sub, s instanceof Blob, s.size);
const m = structuredClone(new Map<string, Blob>([["k", b.slice(1, 3)]]));
console.log(await m.get("k")!.text());
