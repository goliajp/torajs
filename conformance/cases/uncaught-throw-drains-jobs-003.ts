// the jobs a throw out of the top level still runs (§9.5) see the
// declarations after the throw as the throw left them: a let and a
// const never initialized stay in their TDZ, so reading one
// throws a ReferenceError (§9.1.1.1.6 GetBindingValue), while a
// function declaration was instantiated before the body ran
// (§16.2.1.6.4 InitializeEnvironment) and can be called
//
// exit-code: 1
Promise.resolve().then((): void => {
  try {
    console.log(x);
  } catch (e) {
    console.log("let", e instanceof ReferenceError);
  }
  try {
    console.log(y);
  } catch (e) {
    console.log("const", e instanceof ReferenceError);
  }
  console.log(f());
});
console.log("body");
throw new Error("top");
let x: number = 1;
const y: string = "y";
function f(): string {
  return "hoisted";
}
