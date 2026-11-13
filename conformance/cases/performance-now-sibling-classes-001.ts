// performance.now() while two classes own a `now` method: the call
// still reaches the runtime clock, not a class method by name.
class B {
  now(): number {
    return 1;
  }
}
class C {
  now(): number {
    return 2;
  }
}
const bs: (B | C)[] = [new B(), new C()];
console.log(bs[0].now(), bs[1].now(), performance.now() > 0);
