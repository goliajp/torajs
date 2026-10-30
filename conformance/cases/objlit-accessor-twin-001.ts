// an object literal's accessor reached through an object that inherits
// from it runs with the inheriting object as `this` (§10.1.8.1,
// §10.1.9.2): the setter writes the receiver, which grows the own
// property, and the getter reads it back
function mk() {
  return {
    _v: 3,
    get g() {
      return this._v + 20;
    },
    set s(v: number) {
      this._v = v * 2;
    },
  };
}
const p = mk();
const o = Object.create(p);
console.log(o.g, o._v);
o.s = 4;
console.log(o.g, o._v, Object.prototype.hasOwnProperty.call(o, "_v"));
console.log(p.g, p._v);
p.s = 1;
console.log(p.g, o.g);

// two levels down the chain
function mk2() {
  return {
    n: "base",
    m: 1,
    get tag() {
      return this.n + ":" + this.m;
    },
  };
}
const q = Object.create(Object.create(mk2()));
console.log(q.tag);
q.n = "leaf";
console.log(q.tag);
q.m = 7;
console.log(q.tag);

// a getter whose body reads only a capture runs once per read
function counter() {
  let hits = 0;
  return {
    get hit() {
      hits++;
      return hits;
    },
    set hit(v: number) {
      hits = v;
    },
  };
}
const c = Object.create(counter());
console.log(c.hit, c.hit);
c.hit = 10;
console.log(c.hit, Object.prototype.hasOwnProperty.call(c, "hit"));
