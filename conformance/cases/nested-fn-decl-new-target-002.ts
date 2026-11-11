// §9.4.5 GetNewTarget — a `function` declaration nested in a function
// body has its own [[NewTarget]]: the constructor under `new`,
// undefined under a call, whichever way the function is reached.

function outer(): any {
  function inner(this: any, ...args: any[]): void {
    console.log("inner", new.target === inner, args.length);
  }
  new inner(1);
  inner(1, 2);
  return inner;
}
const I: any = outer();
new I();
I();

// reached before its declaration's text, and capturing a parameter
function early(k: number): any {
  const made: any = new Late(k);
  function Late(this: any, v: number): void {
    this.v = v + k;
    console.log("late", new.target === Late, typeof this);
  }
  console.log(made.v);
  return Late;
}
const L: any = early(2);
console.log(new L(5).v);

// declared in a block, and read through an arrow inside it
function block(flag: boolean): any {
  if (flag) {
    function B(this: any): void {
      const nt = () => new.target;
      console.log("block", nt() === B);
    }
    new B();
    B();
    return B;
  }
  return null;
}
const BB: any = block(true);
new BB();

// a nested declaration two levels down
function twoDeep(): any {
  function mid(): any {
    function leaf(this: any): void {
      console.log("leaf", new.target === leaf);
    }
    return leaf;
  }
  return mid();
}
const Leaf: any = twoDeep();
new Leaf();
Leaf();

// Reflect.construct hands a different new.target through
function viaReflect(): void {
  function Base(this: any): void {
    console.log("reflect", new.target === Other);
  }
  function Other(): void {}
  Reflect.construct(Base, [], Other);
}
viaReflect();

// the wrapper shape a deprecating helper builds
function wrap(fn: any): any {
  function deprecated(this: any, ...args: any[]): any {
    if (new.target) {
      return Reflect.construct(fn, args, new.target);
    }
    return fn.apply(this, args);
  }
  return deprecated;
}
class P {
  x: number;
  constructor(x: number) {
    this.x = x;
  }
}
const W: any = wrap(P);
const w: any = new W(4);
console.log(w.x, w instanceof W);
