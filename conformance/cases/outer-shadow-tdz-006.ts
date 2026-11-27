// §13.3.6.1 — a call evaluates its callee before its arguments. A callee
// written before the block's own declaration throws a ReferenceError
// there, so no argument is evaluated and the outer function of the same
// name is never called.
let outerCalls = 0;
function h(x: number): number {
  outerCalls++;
  return x / 2;
}

function argumentOrder() {
  const log: string[] = [];
  const arg = () => {
    log.push("arg");
    return 1;
  };
  try {
    const r = h(arg());
    const h = () => "x";
    return r;
  } catch (e) {
    return (e as Error).name + " args=" + log.length;
  }
}
function statementCall() {
  {
    h(1);
    const h = () => "x";
    return "not reached";
  }
}

function t(label: string, f: () => unknown) {
  try {
    console.log(label, f());
  } catch (e) {
    console.log(label, (e as Error).name);
  }
}
t("order", argumentOrder);
t("statement", statementCall);
console.log("outer calls", outerCalls);
