// A `const` / `let` named like a builtin constructor is the binding a
// bare call in its scope reaches (§9.1.2.1 GetIdentifierReference walks
// the declarative environment before the global object). The builtin's
// own call semantics (ToString / ToNumber / ToBoolean, a fresh Symbol,
// a BigInt) must not answer for it.

const String = (v: any): any => "s:" + v;
let Number = (v: any): any => "n:" + v;
const Boolean = (v: any): any => "b:" + v;
const Object = (v: any): any => "o:" + v;
const Symbol = (v: any): any => "y:" + v;
const BigInt = (v: any): any => "i:" + v;
const RegExp = (v: any): any => "r:" + v;
const Array = (v: any): any => "a:" + v;

console.log(String(7), String("x"), typeof String, String.name);
console.log(Number(7), Number("x"), typeof Number, Number.name);
console.log(Boolean(0), Object(1), Symbol("d"), BigInt(3));
console.log(RegExp("p"), Array(2));
Number = (v: any): any => "m:" + v;
console.log(Number(8));
