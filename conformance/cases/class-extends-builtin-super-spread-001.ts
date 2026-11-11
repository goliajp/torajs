// `super(...)` with a spread argument inside an exotic builtin subclass:
// how many arguments reach the parent's [[Construct]] is known only at
// run time, and the parent's form follows it (§13.3.7.1, §13.3.8.1).
const xs: number[] = [7];
class A1 extends Array {
  constructor(src: any[]) {
    super(...src);
  }
}
const one = new A1(xs);
console.log(one.length, one[0] === undefined, one instanceof A1);
const two = new A1([4, 5]);
console.log(two.length, two[0], two[1]);
const none = new A1([]);
console.log(none.length);
console.log(new A1(["s"]).length, new A1(["s"])[0]);

// a lone leading argument then an empty spread is one argument: a length
class A2 extends Array {
  constructor(n: number) {
    super(n, ...[]);
  }
}
const a2 = new A2(3);
console.log(a2.length, a2[0], a2[2]);

class A3 extends Array {
  constructor(a: number, rest: number[]) {
    super(a, ...rest);
  }
}
const a3 = new A3(1, [2, 3]);
console.log(a3.length, a3.join("-"));

class D extends Date {
  constructor(parts: any[]) {
    super(...parts);
  }
}
const d2 = new D([2020, 1]);
console.log(d2.getFullYear(), d2.getMonth(), d2.getDate(), d2.getHours());
const d7 = new D([2021, 11, 31, 23, 59, 58, 7]);
console.log(d7.getMonth(), d7.getDate(), d7.getSeconds(), d7.getMilliseconds());
console.log(new D([0]).getTime(), isNaN(new D([undefined]).getTime()));
console.log(Math.abs(new D([]).getTime() - Date.now()) < 60000);

class N extends Number {
  constructor(args: any[]) {
    super(...args);
  }
}
console.log(new N([]).valueOf(), new N([undefined]).valueOf(), new N(["4", 9]).valueOf());

class M extends Map {
  constructor(args: any[]) {
    super(...args);
  }
}
console.log(new M([[["k", 2]]]).get("k"), new M([]).size);

class R extends RegExp {
  constructor(args: any[]) {
    super(...args);
  }
}
const r = new R(["a+", "g"]);
console.log(r.source, r.flags, new R(["b"]).flags === "", new R([]).source);

// `then` constructs through the species, which hands one executor
class P extends Promise<number> {
  constructor(...args: any[]) {
    super(...args);
  }
}
try {
  new P();
  console.log("no throw");
} catch (e) {
  console.log(e instanceof TypeError);
}
new P((res: (v: number) => void) => res(5)).then((v) => console.log("p", v));

class U8 extends Uint8Array {
  constructor(args: any[]) {
    super(...args);
  }
}
const u = new U8([[1, 2, 3]]);
console.log(u.length, u[2], new U8([4]).length);

// the spread walks its iterable after the arguments before it
const log: string[] = [];
function tap(name: string, v: any): any {
  log.push(name);
  return v;
}
function* gen() {
  log.push("it");
  yield 1;
  yield 2;
}
class A4 extends Array {
  constructor() {
    super(tap("a", 0), ...gen(), tap("b", 3));
  }
}
const a4 = new A4();
console.log(a4.length, a4.join(","), log.join(","));
