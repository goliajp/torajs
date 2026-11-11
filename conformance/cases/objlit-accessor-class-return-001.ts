// an object literal's getter declared to return a class answers that
// class: the instance it returns keeps the class's methods, accessors
// and fields (§10.1.8.1 OrdinaryGet calls the getter and answers its value)
class Point {
  x: number;
  y: number;
  #tag: string;
  constructor(x: number, y: number) {
    this.x = x;
    this.y = y;
    this.#tag = "p" + x;
  }
  sum(): number {
    return this.x + this.y;
  }
  get twice(): number {
    return 2 * this.sum();
  }
  tag(): string {
    return this.#tag;
  }
}
class Point3 extends Point {
  z: number;
  constructor(x: number, y: number, z: number) {
    super(x, y);
    this.z = z;
  }
  sum(): number {
    return super.sum() + this.z;
  }
}
const o = {
  get p(): Point {
    return new Point(1, 2);
  },
};
console.log(o.p.sum(), o.p.twice, o.p.x, o.p.tag(), o.p instanceof Point);
console.log(({ get p(): Point { return new Point(3, 4); } }).p.sum());

// a getter answering a subclass instance through the base class type
const sub = {
  get p(): Point {
    return new Point3(1, 2, 3);
  },
};
console.log(sub.p.sum(), sub.p.twice, sub.p instanceof Point3);

// a nullable class return
let calls = 0;
const maybe = {
  get p(): Point | null {
    calls++;
    return calls > 1 ? new Point(5, 6) : null;
  },
};
console.log(maybe.p === null, maybe.p?.sum());

// the getter reads the literal's own field
const holder = {
  base: 10,
  get p(): Point {
    return new Point(this.base, 1);
  },
};
console.log(holder.p.sum());
