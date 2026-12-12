// `X.hasOwnProperty("k")` on a built-in constructor or namespace object,
// answered when the program is compiled, against `Object.hasOwn(X, "k")`,
// answered when it runs
function row(label: string, folded: boolean[], live: boolean[]): void {
  console.log(label, folded.join(","), folded.join() === live.join() ? "same" : "DIFF " + live.join(","));
}
row("Map", [Map.hasOwnProperty("groupBy"), Map.hasOwnProperty("prototype"), Map.hasOwnProperty("length"), Map.hasOwnProperty("name"), Map.hasOwnProperty("get"), Map.hasOwnProperty("nope")],
  ["groupBy", "prototype", "length", "name", "get", "nope"].map((k) => Object.hasOwn(Map, k)));
row("Set", [Set.hasOwnProperty("prototype"), Set.hasOwnProperty("length"), Set.hasOwnProperty("name"), Set.hasOwnProperty("add")],
  ["prototype", "length", "name", "add"].map((k) => Object.hasOwn(Set, k)));
row("Object", [Object.hasOwnProperty("groupBy"), Object.hasOwnProperty("hasOwn"), Object.hasOwnProperty("keys"), Object.hasOwnProperty("getOwnPropertyDescriptors"), Object.hasOwnProperty("create"), Object.hasOwnProperty("hasOwnProperty"), Object.hasOwnProperty("prototype")],
  ["groupBy", "hasOwn", "keys", "getOwnPropertyDescriptors", "create", "hasOwnProperty", "prototype"].map((k) => Object.hasOwn(Object, k)));
row("Array", [Array.hasOwnProperty("from"), Array.hasOwnProperty("isArray"), Array.hasOwnProperty("of"), Array.hasOwnProperty("map"), Array.hasOwnProperty("prototype")],
  ["from", "isArray", "of", "map", "prototype"].map((k) => Object.hasOwn(Array, k)));
row("Date", [Date.hasOwnProperty("now"), Date.hasOwnProperty("parse"), Date.hasOwnProperty("UTC"), Date.hasOwnProperty("prototype"), Date.hasOwnProperty("length"), Date.hasOwnProperty("name"), Date.hasOwnProperty("getTime")],
  ["now", "parse", "UTC", "prototype", "length", "name", "getTime"].map((k) => Object.hasOwn(Date, k)));
row("Promise", [Promise.hasOwnProperty("withResolvers"), Promise.hasOwnProperty("resolve"), Promise.hasOwnProperty("all"), Promise.hasOwnProperty("try"), Promise.hasOwnProperty("then"), Promise.hasOwnProperty("prototype")],
  ["withResolvers", "resolve", "all", "try", "then", "prototype"].map((k) => Object.hasOwn(Promise, k)));
row("Symbol", [Symbol.hasOwnProperty("asyncDispose"), Symbol.hasOwnProperty("dispose"), Symbol.hasOwnProperty("iterator"), Symbol.hasOwnProperty("for"), Symbol.hasOwnProperty("keyFor"), Symbol.hasOwnProperty("description")],
  ["asyncDispose", "dispose", "iterator", "for", "keyFor", "description"].map((k) => Object.hasOwn(Symbol, k)));
row("RegExp", [RegExp.hasOwnProperty("escape"), RegExp.hasOwnProperty("prototype"), RegExp.hasOwnProperty("length"), RegExp.hasOwnProperty("name"), RegExp.hasOwnProperty("exec")],
  ["escape", "prototype", "length", "name", "exec"].map((k) => Object.hasOwn(RegExp, k)));
row("Error", [Error.hasOwnProperty("isError"), Error.hasOwnProperty("prototype"), Error.hasOwnProperty("length"), Error.hasOwnProperty("name"), Error.hasOwnProperty("message")],
  ["isError", "prototype", "length", "name", "message"].map((k) => Object.hasOwn(Error, k)));
row("Function", [Function.hasOwnProperty("prototype"), Function.hasOwnProperty("length"), Function.hasOwnProperty("name"), Function.hasOwnProperty("call")],
  ["prototype", "length", "name", "call"].map((k) => Object.hasOwn(Function, k)));
row("Number", [Number.hasOwnProperty("NaN"), Number.hasOwnProperty("EPSILON"), Number.hasOwnProperty("MAX_SAFE_INTEGER"), Number.hasOwnProperty("parseFloat"), Number.hasOwnProperty("isInteger"), Number.hasOwnProperty("toFixed")],
  ["NaN", "EPSILON", "MAX_SAFE_INTEGER", "parseFloat", "isInteger", "toFixed"].map((k) => Object.hasOwn(Number, k)));
row("String", [String.hasOwnProperty("raw"), String.hasOwnProperty("fromCharCode"), String.hasOwnProperty("fromCodePoint"), String.hasOwnProperty("trim")],
  ["raw", "fromCharCode", "fromCodePoint", "trim"].map((k) => Object.hasOwn(String, k)));
row("Boolean", [Boolean.hasOwnProperty("prototype"), Boolean.hasOwnProperty("valueOf")],
  ["prototype", "valueOf"].map((k) => Object.hasOwn(Boolean, k)));
row("BigInt", [BigInt.hasOwnProperty("asIntN"), BigInt.hasOwnProperty("asUintN"), BigInt.hasOwnProperty("toString")],
  ["asIntN", "asUintN", "toString"].map((k) => Object.hasOwn(BigInt, k)));
row("Math", [Math.hasOwnProperty("PI"), Math.hasOwnProperty("SQRT1_2"), Math.hasOwnProperty("hypot"), Math.hasOwnProperty("max"), Math.hasOwnProperty("prototype"), Math.hasOwnProperty("name")],
  ["PI", "SQRT1_2", "hypot", "max", "prototype", "name"].map((k) => Object.hasOwn(Math, k)));
row("JSON", [JSON.hasOwnProperty("parse"), JSON.hasOwnProperty("stringify"), JSON.hasOwnProperty("rawJSON"), JSON.hasOwnProperty("isRawJSON"), JSON.hasOwnProperty("length")],
  ["parse", "stringify", "rawJSON", "isRawJSON", "length"].map((k) => Object.hasOwn(JSON, k)));
row("Reflect", [Reflect.hasOwnProperty("get"), Reflect.hasOwnProperty("ownKeys"), Reflect.hasOwnProperty("construct"), Reflect.hasOwnProperty("defineProperty"), Reflect.hasOwnProperty("keys")],
  ["get", "ownKeys", "construct", "defineProperty", "keys"].map((k) => Object.hasOwn(Reflect, k)));
row("console", [console.hasOwnProperty("log"), console.hasOwnProperty("error"), console.hasOwnProperty("warn"), console.hasOwnProperty("info"), console.hasOwnProperty("debug"), console.hasOwnProperty("nope")],
  ["log", "error", "warn", "info", "debug", "nope"].map((k) => Object.hasOwn(console, k)));
// a proposal method tr's runtime exposes and bun 1.4.5 does not: the folded
// answer follows tr's own runtime, so only the agreement is printed
console.log("Promise.allKeyed", Promise.hasOwnProperty("allKeyed") === Object.hasOwn(Promise, "allKeyed") ? "agrees same" : "DIFF");
console.log(Map.propertyIsEnumerable("groupBy"), Date.propertyIsEnumerable("now"), Math.propertyIsEnumerable("PI"));
const typed: boolean = Map.hasOwnProperty("groupBy");
function f(): boolean {
  return Date.hasOwnProperty("now");
}
if (!Object.hasOwnProperty("hasOwn")) console.log("missing");
console.log(typed, f());
