// Shrink then regrow an `any[]` holding heap values, very long lengths,
// and a non-extensible array with holes.
const f: any[] = ["a", "b", { c: 1 }, [4]];
f.length = 2;
f.length = 4;
console.log(f[2], 2 in f, Object.keys(f).join(), JSON.stringify(f));
f[3] = { d: 2 };
f.length = 1;
f.length = 6;
const filler: any[] = [];
for (let i = 0; i < 6; i++) filler.push([i]);
console.log(f.length, 3 in f, JSON.stringify(f), filler[5][0]);

const g: any[] = [];
g.length = 4294967295;
console.log(g.length, 5 in g, g[5]);
const h: any[] = [];
h.length = 1000000;
h[999999] = 1;
console.log(h.length, 0 in h, h[999999], h[500000]);

const z: any[] = [];
z.length = 2;
Object.preventExtensions(z);
try {
  z[0] = 1;
  console.log("no throw");
} catch (err) {
  console.log(err instanceof TypeError);
}
console.log(0 in z, z.length);
