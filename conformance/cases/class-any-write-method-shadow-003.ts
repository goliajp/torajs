// The own property that shadows a class method is called with the
// instance as `this` and the call's own arguments (§13.3.6.1 EvaluateCall,
// §7.3.14 Call): a function, a getter's answer, a borrowed builtin
// method, and a throw out of the own function.
function call(f: () => unknown): void {
  try {
    console.log(f());
  } catch (e) {
    const err = e as Error;
    console.log(err.constructor.name, err instanceof RangeError ? err.message : "");
  }
}

class Calc {
  k = 3;
  combine(a: number, b: number): number {
    return a - b;
  }
}
const c = new Calc();
(c as any).combine = (a: number, b: number) => a * b + 100;
call(() => c.combine(6, 7));
call(() => c.combine(c.k + 1, c.k * 2));
call(() => new Calc().combine(6, 7));

const holder = {
  k: 40,
  read(this: { k: number }, d: number) {
    return this.k + d;
  },
};
class Box {
  k = 1;
  read(d: number): number {
    return d;
  }
}
const b = new Box();
(b as any).read = holder.read;
call(() => b.read(2));

class G {
  tag(): string {
    return "proto";
  }
}
const g = new G();
Object.defineProperty(g, "tag", { get: () => () => "from getter" });
call(() => g.tag());

class T {
  describe(): string {
    return "proto";
  }
}
const t = new T();
(t as any).describe = Object.prototype.toString;
call(() => t.describe());

class Boom {
  go(): number {
    return 1;
  }
}
const bm = new Boom();
(bm as any).go = () => {
  throw new RangeError("own threw");
};
call(() => bm.go());
(bm as any).go = null;
call(() => bm.go());
