// a delay whose ToNumber throws arms nothing
let ran = false;
try {
  setTimeout(() => { ran = true; }, Symbol("x") as any);
} catch (e: any) {
  console.log("threw", e instanceof TypeError);
}
const bad: any = { valueOf() { throw new Error("no number"); } };
try {
  setInterval(() => { ran = true; }, bad);
} catch (e: any) {
  console.log("threw", e.message);
}
setTimeout(() => console.log("ran", ran), 5);
