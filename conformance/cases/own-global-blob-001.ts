// A module's own Blob class leaves the built-in Blob on the global
// object, which a built-in File extends.
class Blob {
  mine = 1;
}
const G: any = globalThis.Blob;
console.log(typeof G, G === (Blob as any), new File(["a"], "f.txt") instanceof G, G.name, new Blob().mine);
