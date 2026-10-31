// A method whose return reads a field an any-lane write may leave
// holding a value of another kind hands that value back as it is.
class P {
  x = 1;
  sum() {
    return this.x + 1;
  }
  local() {
    const t = this.x + 1;
    return t;
  }
}
const p = new P();
(p as any).x = "seven";
console.log(p.sum());
console.log(p.local());
console.log(typeof p.sum());

// the same kind of value keeps the number
class N {
  x = 1;
  sum() {
    return this.x + 1;
  }
}
const n = new N();
(n as any).x = 9;
console.log(n.sum());

// a field nobody writes through the any lane
class K {
  k = 2;
  twice() {
    return this.k * 2;
  }
}
console.log(new K().twice());

// a write of a field the class does not declare
class U {
  u = 3;
  get3() {
    return this.u;
  }
}
const u = new U();
(u as any).nope = "x";
console.log(u.get3(), (u as any).nope);
