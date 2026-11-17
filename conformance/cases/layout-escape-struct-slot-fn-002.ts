// A function-typed field of an object literal holds an `any` value: a
// function that answers another type than the field's type spells. The
// field read into a binding, from main and from a function body, still
// answers the very function the literal holds, and calling the binding
// answers what that function returns.
type F = () => number;
const word = (): string => "forty-two";
const no = (): boolean => false;
const g: any = word;
const o: { f: F } = { f: g };
console.log(o.f === word, o.f());
const read = o.f;
console.log(read === word, read(), typeof read());

function viaParam(q: { f: F }, want: unknown): string {
  const h = q.f;
  return `${q.f === want} ${h === want} ${q.f()} ${h()} ${typeof h()}`;
}
console.log(viaParam(o, word));

const b: any = no;
const p: { f: F } = { f: b };
const pick = p.f;
console.log(pick(), String(pick()), typeof pick());
console.log(viaParam(p, no));
