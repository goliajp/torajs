// ambient class declarations, generic heritage with object type
// arguments and an abstract one, bind nothing
declare class C<T> extends Object implements Iterable<{ a: T }> {
  x: number;
  static s: string;
  constructor(a: string);
  m(): void;
  get g(): number;
  [k: string]: unknown;
}
declare abstract class A {
  abstract m(): void;
}
declare class N<T extends Array<Array<T>>> {}
console.log(typeof C, typeof A, typeof N);
