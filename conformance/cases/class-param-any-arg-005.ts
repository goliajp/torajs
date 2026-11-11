// A value class (number-only, held in an array, never in an `any` or
// a class-typed parameter) beside a class whose parameter takes `any`
// arguments: the instance takes the typed body, an object of no class
// the widened one, and the value class's array keeps its elements.
class Token {
  kind: number;
  value: number;
  constructor(kind: number, value: number) {
    this.kind = kind;
    this.value = value;
  }
}
class P {
  a: number;
  b: number;
  constructor(a: number, b: number) {
    this.a = a;
    this.b = b;
  }
  norm(): number {
    return this.a * 10 + this.b;
  }
}
function norm(t: P): number {
  return t.norm();
}
function make(n: number): Token[] {
  const ts: Token[] = [];
  for (let i = 0; i < n; i = i + 1) ts.push(new Token(i, i * 2));
  return ts;
}
function main(): void {
  const ts = make(parseInt(process.argv[2] ?? "10", 10));
  let s = 0;
  for (let i = 0; i < ts.length; i = i + 1) {
    s = s + ts[i].kind + ts[i].value;
  }
  console.log(s);
  const inst: any = new P(2, 4);
  console.log(norm(inst));
  const o: any = { a: 3, b: 4, norm: () => 99 };
  console.log(norm(o));
  const half: any = { a: 5 };
  try {
    console.log(norm(half));
  } catch (e) {
    console.log(e instanceof TypeError);
  }
  const t2 = ts[2];
  console.log(t2.kind * 10 + t2.value);
}
main();
