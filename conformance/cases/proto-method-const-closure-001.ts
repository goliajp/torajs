// Object.prototype.isPrototypeOf stored in an unannotated binding and
// called through .call inside closures and conditions: the call's
// result is whatever the method returns, so `&&` / `||` / `?:` keep it
// as is (§20.1.3.4, §20.2.3.3, §13.13)
const isP = Object.prototype.isPrototypeOf;
class S { tag: number = 1; }
class W {}
class D extends W {}
Object.defineProperty(W, Symbol.hasInstance, {
  value: function (this: any, o: any): boolean {
    if (typeof this === "function" && isP.call(this.prototype, o)) return true;
    if (this !== W) return false;
    return o !== null && o !== undefined && o.s instanceof S;
  },
});
const duck: any = { s: new S() };
console.log(new W() instanceof W, new D() instanceof W, duck instanceof W, duck instanceof D, ({}) instanceof W);

const g = function (this: any, o: any): boolean {
  if (typeof this === "function" && isP.call(this.prototype, o)) return true;
  return false;
};
const h = function (this: any, o: any): boolean {
  if (isP.call(this.prototype, o)) return true;
  return false;
};
console.log(g.call(W, new D()), g.call(D, new W()), g.call(W, {}), h.call(W, new D()), h.call(D, new W()));

class A {}
class B extends A {}
const a: any = new A();
const yes: boolean = a !== null;
if (yes && isP.call(B.prototype, a)) console.log("yes"); else console.log("no");
{
  const isQ = Object.prototype.isPrototypeOf;
  const s = yes && isQ.call(B.prototype, a);
  console.log(s);
}

const forms = (): string => {
  const u = yes || isP.call(B.prototype, a);
  const v = yes ? isP.call(B.prototype, a) : false;
  let w = true;
  w = isP.call(B.prototype, a);
  const arr: boolean[] = [isP.call(B.prototype, a)];
  return u + " " + v + " " + w + " " + arr[0] + " " + (isP.call(B.prototype, a) === false);
};
function ret(): boolean { const q: any = Object.prototype.isPrototypeOf; return q.call(B.prototype, a); }
console.log(forms(), ret());

const o: any = { a: 1 };
const hop = o.hasOwnProperty;
const ts = o.toString;
const vo = o.valueOf;
const ipo = o.isPrototypeOf;
const yesO: boolean = o !== null;
const fo = (): string => (yesO && hop.call(o, "a")) + " " + (yesO && ipo.call(o, o)) + " " + (yesO && ts.call(o)) + " " + (yesO && vo.call(o) === o);
console.log(fo());
function go(): string {
  return hop.call(o, "a") + " " + ipo.call(o, o) + " " + ts.call(o);
}
console.log(go());

class U1 { a: number = 1; }
class U2 { b: number = 2; }
const pick = (n: number): U1 | U2 => (n > 0 ? new U1() : new U2());
const u = pick(1);
const uip = u.isPrototypeOf;
const yesU: boolean = u !== null;
const fu = (): string => (yesU && uip.call(U1.prototype, u)) + " " + (yesU && uip.call(U2.prototype, u));
console.log(fu());
function gu(): string {
  return uip.call(U1.prototype, u) + " " + uip.call(U2.prototype, u);
}
console.log(gu());
