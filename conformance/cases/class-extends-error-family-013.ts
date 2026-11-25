
function attempt(label: string, f: () => any): void {
  try {
    console.log(label, f());
  } catch (e: any) {
    console.log(label, "threw", e.name, e.message);
  }
}
attempt("event-local", () => {
  const B: any = (globalThis as any).Event;
  console.log("got", typeof B);
  class E extends B {}
  console.log("defined", typeof E);
  const e: any = new E("x");
  console.log("constructed");
  return [e instanceof E, e instanceof B, e.constructor === E, Object.prototype.toString.call(e), E.name].join(" ");
});
