// JSON.stringify and the implicit coercions over Number / String /
// Boolean objects whose own entries or subclass reach ToPrimitive
// (no prototype is written here)

const plainN: any = new Number(8.5);
const plainS: any = new String("str");
console.log(JSON.stringify([plainN, plainS, new Boolean(false)]));

const ownN: any = new Number(42);
ownN.toString = function () {
  return "never";
};
ownN.valueOf = function () {
  return 2;
};
console.log(JSON.stringify(ownN), JSON.stringify({ k: [ownN] }));
console.log(+ownN, ownN * 3, String(ownN), `${ownN}`);

const ownS: any = new String("str");
ownS.toString = function () {
  return "fromToString";
};
ownS.valueOf = function () {
  return "fromValueOf";
};
console.log(JSON.stringify(ownS), JSON.stringify({ k: ownS }));
console.log(String(ownS), `${ownS}`, ownS + "");

// an own entry unrelated to the conversion leaves the builtin answer
const tagged: any = new Number(7);
tagged.label = "x";
const taggedS: any = new String("ab");
taggedS.label = "y";
console.log(JSON.stringify([tagged, taggedS]), +tagged, String(taggedS), `${tagged}`);

// a Boolean object unwraps [[BooleanData]] with no lookup
const ownB: any = new Boolean(true);
ownB.valueOf = function () {
  return false;
};
ownB.toString = function () {
  return "no";
};
console.log(JSON.stringify(ownB), JSON.stringify([ownB]), String(ownB));

// @@toPrimitive is part of ToNumber / ToString
const hooked: any = new Number(1);
hooked[Symbol.toPrimitive] = function (hint: string) {
  return hint === "number" ? 7 : "seven";
};
console.log(JSON.stringify(hooked), JSON.stringify({ x: 1 }, null, hooked).length);

// a throwing conversion propagates out of stringify
const abruptN: any = new Number(3.14);
abruptN.valueOf = function () {
  throw new Error("valueOf threw");
};
try {
  JSON.stringify({ key: abruptN });
  console.log("no throw");
} catch (e: any) {
  console.log("caught", e.message);
}
const abruptS: any = new String("s");
abruptS.toString = function () {
  throw new Error("toString threw");
};
try {
  JSON.stringify([abruptS]);
  console.log("no throw");
} catch (e: any) {
  console.log("caught", e.message);
}

// space and the replacer list convert their wrappers the same way
const obj = { a: [1], b: { c: 2 } };
const spaceN: any = new Number(1);
spaceN.valueOf = function () {
  return 3;
};
const spaceS: any = new String("xxx");
spaceS.toString = function () {
  return "--";
};
console.log(JSON.stringify(obj, null, spaceN) === JSON.stringify(obj, null, 3));
console.log(JSON.stringify(obj, null, spaceS) === JSON.stringify(obj, null, "--"));
const spaceBad: any = new Number(2);
spaceBad.valueOf = function () {
  throw new Error("space threw");
};
try {
  JSON.stringify(obj, null, spaceBad);
  console.log("no throw");
} catch (e: any) {
  console.log("caught", e.message);
}
const keyN: any = new Number(10);
keyN.toString = function () {
  return "toString";
};
const keyS: any = new String("str");
keyS.toString = function () {
  return "valueOf";
};
console.log(JSON.stringify({ 10: 1, str: 2, toString: 3, valueOf: 4 }, [keyN, keyS]));
const keyBad: any = new String("a");
keyBad.toString = function () {
  throw new Error("key threw");
};
try {
  JSON.stringify({ a: 1 }, [keyBad]);
  console.log("no throw");
} catch (e: any) {
  console.log("caught", e.message);
}

// a subclass method is what the lookup finds
class Num extends Number {
  valueOf() {
    return 100;
  }
}
class Str extends String {
  toString() {
    return "sub";
  }
}
const sn: any = new Num(5);
const ss: any = new Str("base");
console.log(JSON.stringify([sn, ss]), +sn, String(ss));
