"use strict";
// arguments of every counted kind, read out of a global the callee
// clears, stay alive for the whole call; the callee then allocates the
// freed size classes before it reads its parameter again
const R: string = Date.now() > 0 ? "r" : "q";
function churn(): number {
  const a: any[] = [];
  for (let i = 0; i < 400; i++) {
    a.push(BigInt(i) * 99999999999999999999n);
    a.push(new Date(i));
    a.push(new RegExp("q" + i));
    a.push(new Uint8Array([i & 255, 9, 9]));
    a.push({ k: "y" + i + R });
  }
  return a.length;
}
function t(name: string, f: () => any): void {
  try {
    console.log(name, f());
  } catch (e: any) {
    console.log(name, "threw", String(e));
  }
}

let GB: bigint | null = BigInt(R.length) + 12345678901234567890123n;
function fb(a: bigint): string {
  GB = null;
  churn();
  return String(a);
}
t("bigint", () => fb(GB!));

let GR: RegExp | null = new RegExp("a" + R + "+");
function fr(a: RegExp): string {
  GR = null;
  churn();
  return a.source + ":" + a.test("a" + R + R);
}
t("regexp", () => fr(GR!));

let GD: Date | null = new Date(1700000000000 + R.length);
function fd(a: Date): string {
  GD = null;
  churn();
  return String(a.getTime());
}
t("date", () => fd(GD!));

let GU: Uint8Array | null = new Uint8Array([R.length, 2, 3]);
function fu(a: Uint8Array): string {
  GU = null;
  churn();
  return a.join(",");
}
t("typed-array", () => fu(GU!));

let GY: symbol | null = Symbol("s" + R + "-desc");
function fy(a: symbol): string {
  GY = null;
  churn();
  return String(a.description);
}
t("symbol", () => fy(GY!));

let HB: any = BigInt(R.length) + 98765432109876543210987n;
function hb(a: any): string {
  HB = null;
  churn();
  return String(a);
}
t("any-bigint", () => hb(HB));

let HD: any = new Date(1600000000000 + R.length);
function hd(a: any): string {
  HD = null;
  churn();
  return String(a.getTime());
}
t("any-date", () => hd(HD));

let HU: any = new Uint8Array([R.length, 5, 6]);
function hu(a: any): string {
  HU = null;
  churn();
  return a.join(",");
}
t("any-typed-array", () => hu(HU));

let GP: Promise<string> | null = Promise.resolve("p" + R + "-value");
function fp(a: Promise<string>): Promise<string> {
  GP = null;
  churn();
  return a;
}
fp(GP!).then((v: string): void => console.log("promise", v));
