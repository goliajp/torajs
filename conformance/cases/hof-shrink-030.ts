// forEach over an Array subclass instance whose push shortens it
class Sneaky extends Array<string> {
  push(...items: string[]): number { this.length = 1; churn(); return this.length; }
}
const junk: string[] = [];
function churn(): void { for (let i = 0; i < 8; i++) junk[junk.length] = "x" + i + junk.length; }
const arr: string[] = new Sneaky();
for (let i = 0; i < 5; i++) { arr[i] = "v" + i; }
let seen = "";
function run(xs: string[]): void {
  xs.forEach((v) => { seen = seen + v + "|" + v.length + ","; xs.push("y"); });
}
run(arr);
console.log(seen, arr.length);
