// ambient function declarations: overloads, type parameters with
// object constraints, rest parameters, a parameter list over several
// lines and type predicates; none of them binds a function
declare function f(a: number): string;
declare function f(a: string): string
declare function g<T extends { a: number }>(x: T, ...rest: Array<{ b: string }>): T;
declare function h(
  a: number,
  b?: string,
): { r: number }
declare function isStr(x: unknown): x is string;
declare function must(x: unknown): asserts x;
declare function mustStr(x: unknown): asserts x is string;
console.log(typeof f, typeof g, typeof h, typeof isStr, typeof must, typeof mustStr);
try {
  f(1);
} catch (e: any) {
  console.log(e instanceof ReferenceError, e.message);
}
