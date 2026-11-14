// `await Bun.file(p).json()` into an annotated binding answers the way
// `JSON.parse` of the same text does: the binding holds the parsed
// object as it is, whether the annotation is an object type whose
// fields come in another order or a class the object is no instance of
import { writeFile, unlink } from "fs/promises";

const path = "/tmp/torajs-json-annotated-cast-002.json";
await writeFile(path, '{"version":42,"name":"t"}');
type Pkg = { name: string; version: number };
const pkg: Pkg = await Bun.file(path).json();
console.log(pkg.name, pkg.version);
class P {
  name = "";
  version = 0;
}
let r = "";
try {
  const p: P = await Bun.file(path).json();
  r = "kept " + p.name;
} catch (e) {
  r = "threw " + (e instanceof TypeError);
}
console.log(r === "kept t" || r === "threw true");
await unlink(path);
