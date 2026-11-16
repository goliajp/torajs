// a method replaced on the instance gets the arguments as written: no
// rest array of the class's method, no default of the class's method
class Ticker {
  tick(cb: (...a: any[]) => void, ...args: any[]): void {
    console.log("class tick", args.length);
    cb(...args);
  }
  put(k: number, v = 5): number {
    return k + v;
  }
}
const t = new Ticker();
(t as any).tick = (cb: (...a: any[]) => void, ...args: any[]): void => {
  console.log("replacement", args.length);
  cb(...args);
};
(t as any).put = (...a: any[]): number => a.length;
t.tick(() => console.log("callback one"));
t.tick((n: number) => console.log("callback two", n), 2);
console.log(t.put(1), t.put(1, undefined), t.put(1, 2));
