"use strict";
// an `any` argument read out of a global the callee clears stays alive
// through `super` calls, `call` / `apply`, `Reflect.apply` and tagged
// templates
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

let GS: any = mka("sp");
class P {
  m(a: any): string {
    GS = null;
    churn();
    return showa(a);
  }
}
class C extends P {
  m(a: any): string {
    return "c";
  }
  run(): string {
    return super.m(GS);
  }
}
t("super", () => new C().run());

let GC: any = mka("ca");
function fc(a: any): string {
  GC = null;
  churn();
  return showa(a);
}
t("call", () => fc.call(null, GC));

let GA: any = mka("ap");
function fa(a: any): string {
  GA = null;
  churn();
  return showa(a);
}
t("apply", () => fa.apply(null, [GA]));

let GR: any = mka("ra");
function fr(a: any): string {
  GR = null;
  churn();
  return showa(a);
}
t("reflect-apply", () => Reflect.apply(fr, null, [GR]));

let GT: any = mka("tt");
function tag(s: TemplateStringsArray, a: any): string {
  GT = null;
  churn();
  return s[0] + showa(a);
}
t("tagged", () => tag`x${GT}`);
