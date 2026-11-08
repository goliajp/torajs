// a Number or String object `space` converts before anything is
// serialized: its valueOf throwing ends the call, no toJSON runs
const seen: string[] = [];
const value = {
  toJSON() {
    seen.push("toJSON");
    return 1;
  },
};
const badSpace: any = new Number(2);
badSpace.valueOf = () => {
  throw new RangeError("space");
};
try {
  JSON.stringify(value, null, badSpace);
} catch (e) {
  console.log("static", (e as Error).name, seen.length);
}
try {
  JSON.stringify(value, ["a"], badSpace);
} catch (e) {
  console.log("replacer", (e as Error).name, seen.length);
}
const proto = Number.prototype as any;
const saved = proto.valueOf;
delete proto.valueOf;
console.log(JSON.stringify([1], null, new Number(3) as any));
proto.valueOf = saved;
Object.defineProperty(Number.prototype, "valueOf", {
  get() {
    return () => 1;
  },
  configurable: true,
});
console.log(JSON.stringify([1], null, new Number(3) as any));
