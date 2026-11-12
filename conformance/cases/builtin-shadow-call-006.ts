// The compiler's own throws raise the realm's intrinsics, whatever the
// program binds those names to: RequireObjectCoercible in a
// destructuring (§8.6.2 → %TypeError%), a direct eval whose source does
// not parse (§19.2.1.1 → %SyntaxError%), and import()'s attribute
// checks (§13.3.10: a non-string attribute value is a TypeError; `type:
// "json"` on a source module fails its load with a SyntaxError).

function TypeError(this: any, m: any) {
  this.m = "user:" + m;
}
const SyntaxError: any = (m: any): any => ({ m: "user:" + m });

function shape(e: any): string {
  return e instanceof Error ? e.name : "not an error: " + JSON.stringify(e);
}

function destructure(o: any): string {
  try {
    const { a } = o;
    return "no throw " + a;
  } catch (e) {
    return shape(e);
  }
}

function inParam(TypeError: any, o: any): string {
  try {
    const [b] = o;
    const { c } = b;
    return "no throw " + c + TypeError;
  } catch (e) {
    return shape(e);
  }
}

function evalBad(): string {
  try {
    eval("(((");
    return "no throw";
  } catch (e) {
    return shape(e);
  }
}

function U(this: any, m: any) {
  this.name = "user";
  this.m = m;
}

function evalInParam(SyntaxError: any): string {
  try {
    eval("(((");
    return "no throw";
  } catch (e) {
    return shape(e) + " " + (SyntaxError === U);
  }
}

async function load(tag: string, opts: any): Promise<void> {
  try {
    await import("./builtin-shadow-call-006-lib.ts", opts);
    console.log(tag, "ok");
  } catch (e) {
    console.log(tag, shape(e));
  }
}

async function main(): Promise<void> {
  console.log(destructure(null), destructure(undefined));
  console.log(inParam((m: any) => "p:" + m, [null]));
  console.log(evalBad(), evalInParam(U), inParam(U, [null]));
  await load("nonstr", { with: { type: 1 } });
  await load("json", { with: { type: "json" } });
  await load("plain", undefined);
  console.log(typeof TypeError, new (TypeError as any)(1).m, SyntaxError(2).m);
}
main();
