function boom(): number {
  throw new Error("init failed");
}
console.log("before init");
export const v = boom();
console.log("not reached");
