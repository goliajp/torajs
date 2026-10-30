// The resolving functions `new Promise` hands its executor return
// undefined, so a call of one read as a value is undefined.
const p1 = new Promise<number>((r) => r(1));
p1.then((v) => console.log("p1", v));
const p2 = new Promise<number>((res, rej) => rej(2));
p2.catch((e) => console.log("p2", e));
const p3 = new Promise<string>((r) => {
  const x = r("a");
  console.log("x", x, typeof x);
});
p3.then((v) => console.log("p3", v));
new Promise((r) => console.log("ret", r(4)));
new Promise<number>((res, rej) => console.log(`tpl ${rej(5)}`)).catch(() => {});
// a resolving function replaced by one that returns a value
new Promise<number>((set) => {
  set = ((v: number) => v + 4) as any;
  console.log("r5", set(5));
});
