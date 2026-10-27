// A method whose body calls super, reached through an any receiver,
// binds a default that is not a literal; a single owner and an
// override that keeps the base's default alike.
function seed(): number {
  return 40;
}
class A {
  base(): number {
    return 1;
  }
  m(x: number = seed() + 2): number {
    return x;
  }
}
class B extends A {
  base(): number {
    return super.base() + 10;
  }
  m(x: number = seed() + 2): number {
    return super.m(x) + this.base();
  }
}
class C extends A {
  only(k: number = seed()): number {
    return super.base() + k;
  }
}
const loose: any = new B();
console.log(loose.m(), loose.m(1));
const c: any = new C();
console.log(c.only(), c.only(2));
const typed: A = new B();
console.log(typed.m(), new C().only());
