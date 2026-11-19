// the wrongly grown cell dies inside a function, so its teardown walks the range
function once(k: number): number {
  const x: any[] = ["s" + k, { k }, [k]];
  x.length = 4294967295;
  x.length = 300;
  x.length = 600 + (k % 7);
  let present = 0;
  for (let i = 0; i < x.length; i++) { if (i in x) present++ }
  return present * 1000 + (x[150] === undefined ? 0 : 1);
}
let acc = 0;
for (let k = 0; k < 2000; k++) acc += once(k);
console.log(acc);
function viaDefine(k: number): string {
  const y: any[] = [k, "t"];
  y.length = 4000000000;
  y.length = 64;
  Object.defineProperty(y, "length", { value: 128 });
  return Object.keys(y).join() + ":" + String(y[40]);
}
let last = "";
for (let k = 0; k < 500; k++) last = viaDefine(k);
console.log(last);
