// A static method whose body reads `this` is called through its
// receiver-taking twin at three kinds of site: a spread call
// `C.m(...xs)`, a cast call `(C.m as any)(…)`, and an inherited call
// `Sub.m(…)`. A plain direct call of the same method next to any of
// them still sees the arguments it was given (§10.4.4 CreateUnmappedArgumentsObject).
const xs = [7, 8];
class A {
  static m() { return [this === A, arguments.length, arguments[2]]; }
}
console.log(A.m(...xs), A.m(1, 2, 3));

class B {
  static m() { return [this === B, arguments.length, arguments[2]]; }
}
console.log((B.m as any)(1), B.m(1, 2, 3));

class Base {
  static m() { return [this === Base, arguments.length, arguments[2]]; }
}
class Sub extends Base {}
console.log(Sub.m(1), Base.m(1, 2, 3));

class G {
  static *m() { yield this === G; yield arguments.length; yield arguments[2]; }
}
console.log([...G.m(...xs)], [...G.m(4, 5, 6)], [...(G.m as any)(9)]);
