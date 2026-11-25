// A Promise chain read by `await` while a class declares `then`.
function churn(n: number): string {
  let s = "";
  for (let i = 0; i < n; i++) {
    s = "pad" + i + "-" + s.length;
  }
  return s;
}

class Other {
  then(cb: (v: string) => void): void {
    cb("x");
  }
}
new Other().then((s: string) => { console.log("user", s); });

async function main(): Promise<void> {
  const s = await Promise.resolve(3).then((v: any) => "s" + v + churn(4).length);
  const t = await Promise.resolve("q").then((v: any) => ({ tag: "o" + v, pad: churn(3) }));
  const c = churn(16);
  console.log("await", s, t.tag, t.pad.length, c.length);
}
main();
