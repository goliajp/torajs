// exit-code: 1
// an exit listener reads top-level bindings after an uncaught throw
// statement: they are still alive when it runs
class Box {
  items: string[] = ["a", "b", "c"];
}
const xs = [1, 2];
const name = "top" + xs.length;
const box = new Box();
process.on("exit", (code: number) => console.log(code, xs.length, name, box.items.join("")));
throw new Error("x");
