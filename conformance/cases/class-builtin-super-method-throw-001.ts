// a method whose only raise is `super.m()` resolved on a builtin
// prototype: a sibling method's `this.m()` stops at the raise

class S extends Set<number> {
  missing(): number {
    super.nope();
    return 1;
  }
  run(): number {
    this.missing();
    console.log("after missing");
    return 1;
  }
}

const s = new S();
try {
  s.run();
  console.log("no throw");
} catch (e) {
  console.log("run", e instanceof TypeError);
}

class M extends Map<string, number> {
  look(): number {
    super.nope(1);
    return 2;
  }
  twice(): number {
    const a = this.look();
    console.log("after look", a);
    return a + this.look();
  }
}

try {
  console.log(new M().twice());
} catch (e) {
  console.log("twice", e instanceof TypeError);
}
console.log("end");
