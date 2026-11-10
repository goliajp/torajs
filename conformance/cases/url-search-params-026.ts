// a record's members are read in own-key order and each is converted
// to a string as soon as it is read, before the next member's getter
// runs; a non-enumerable member is not read
const log: string[] = [];
const v = (s: string) => ({
  toString() {
    log.push("str " + s);
    return s;
  },
});
const o: any = {};
Object.defineProperty(o, "b", {
  get() {
    log.push("get b");
    return v("2");
  },
  enumerable: true,
});
Object.defineProperty(o, "1", {
  get() {
    log.push("get 1");
    return v("one");
  },
  enumerable: true,
});
Object.defineProperty(o, "hidden", {
  get() {
    log.push("get hidden");
    return v("x");
  },
  enumerable: false,
});
Object.defineProperty(o, "a", {
  get() {
    log.push("get a");
    return v("3");
  },
  enumerable: true,
});
console.log(new URLSearchParams(o).toString());
console.log(log.join(", "));
const s: any = { z: "0" };
s[Symbol("k")] = "w";
try {
  new URLSearchParams(s);
  console.log("no throw");
} catch (e) {
  console.log(e instanceof TypeError);
}
const t: any = {};
Object.defineProperty(t, Symbol("hid"), { value: "w", enumerable: false });
t.y = "9";
console.log(new URLSearchParams(t).toString());
// keys that differ only in a lone surrogate convert to one name,
// which keeps its first place and takes the last value
const w: any = { "\uD800": "a", x: "1", "\uFFFD": "b" };
console.log(new URLSearchParams(w).toString());
const u: any = { "\uFFFD": "a", x: "1", "\uDC00": "b", y: "2", "\uD800": "c" };
console.log(new URLSearchParams(u).toString());
