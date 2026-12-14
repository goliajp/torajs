// premise probe: a to-primitive hook installed through a define static held as a value, under a key built at run time
const dp = Object.defineProperty;
const dps = Object.defineProperties;
const parts: string[] = ["value", "Of"];
const k: string = parts.join("");
const a: any = {};
dp(a, k, { value: function () { return 42; } });
console.log(+a);
const b: any = {};
const bag: any = {};
bag[k] = { value: function () { return 7; } };
dps(b, bag);
console.log(b + 1);
