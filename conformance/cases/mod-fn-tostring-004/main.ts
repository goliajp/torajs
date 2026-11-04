// The helpers `using`, `await using` and the disposable stacks bring in
// are parsed from text of their own; none of it may cut a byte out of
// the source text an entry or module function answers (§20.2.3.5).
import { mix } from "./lib.ts";

function entry(n: number, label: string): string {
  let out: string = label, i = 0;
  while (i < n) {
    const step: number = i * 3;
    out = out + ":" + step;
    i += 1;
  }
  return out as string;
}

class Res {
  name: string;
  constructor(name: string) {
    this.name = name;
  }
  [Symbol.dispose](): void {
    console.log("dispose", this.name);
  }
}

{
  using r = new Res("block");
  const st = new DisposableStack();
  st.defer(() => console.log("deferred"));
  st.dispose();
  console.log("in block", r.name);
}

async function run(): Promise<void> {
  await using x = { [Symbol.asyncDispose]() { console.log("async dispose"); return Promise.resolve(0); } } as any;
  const ast = new AsyncDisposableStack();
  ast.defer(() => console.log("async deferred"));
  await ast.disposeAsync();
  console.log("in run");
}

console.log(String(mix));
console.log(String(entry));
console.log(mix(3, 4), entry(5, "e"));
await run();
