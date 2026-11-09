// an index past the end of an array whose length is not writable is
// refused through an any key as through a number one (§10.4.2.1)
const k: any = process.argv.length > 100 ? 0 : 1;

const a: number[] = [1];
Object.defineProperty(a, "length", { writable: false });
try {
  a[k] = 2;
  console.log("wrote");
} catch (e) {
  console.log((e as Error).constructor.name);
}
console.log(a.length, a[1]);

const b: any[] = ["x"];
Object.defineProperty(b, "length", { writable: false });
try {
  b[k] = "y";
  console.log("wrote");
} catch (e) {
  console.log((e as Error).constructor.name);
}
console.log(b.length, b[1]);

const c: number[] = [1, 2];
Object.defineProperty(c, "length", { writable: false });
c[k - 1] = 9;
console.log(c[0], c.length);
