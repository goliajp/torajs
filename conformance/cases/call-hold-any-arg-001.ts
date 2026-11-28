"use strict";
// an `any` argument read out of a place the callee overwrites stays
// alive for the whole call; the callee then allocates the freed size
// class before it reads its parameter again
const R: string = Date.now() > 0 ? "r" : "q";
function mka(k: string): any {
  const s: any = k + R;
  return { k: s, pad: [s, s, s] };
}
function churn(): number {
  const b: any[] = [];
  for (let i = 0; i < 400; i++) b.push(mka("y" + i));
  return b.length;
}
function showa(a: any): string {
  return a.k + ":" + a.pad.join("");
}
function t(name: string, f: () => any): void {
  try {
    console.log(name, f());
  } catch (e: any) {
    console.log(name, "threw", String(e));
  }
}

let GA: any = mka("ga");
function fa(a: any): string {
  GA = null;
  churn();
  return showa(a);
}
t("global", () => fa(GA));

const XA: any[] = [mka("ea0"), mka("ea1")];
function fx(a: any): string {
  XA[0] = mka("other");
  churn();
  return showa(a);
}
t("element", () => fx(XA[0]));

class KA {
  static inst: any = null;
}
KA.inst = mka("sf");
function fk(a: any): string {
  KA.inst = null;
  churn();
  return showa(a);
}
t("static-field", () => fk(KA.inst));

function outer(): string {
  let c: any = mka("cap");
  const drop = (): void => {
    c = null;
  };
  const f = (a: any): string => {
    drop();
    churn();
    return showa(a);
  };
  return f(c);
}
t("captured", outer);

class Base {
  take(a: any): string {
    return "base:" + showa(a);
  }
}
class Sub extends Base {
  take(a: any): string {
    GV = null;
    churn();
    return "sub:" + showa(a);
  }
}
let GV: any = mka("virt");
const objs: Base[] = [new Base(), new Sub()];
const o: Base = objs[Date.now() > 0 ? 1 : 0];
t("virtual", () => o.take(GV));

let GW: any = mka("fwd");
function g(a: any): string {
  GW = null;
  churn();
  return showa(a);
}
function fw(a: any): string {
  return g(a);
}
t("forwarded", () => fw(GW));
