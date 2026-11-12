// §9.10 — a FinalizationRegistry that becomes unreachable together
// with the targets it watches (each target holds the registry, the
// cleanup callback holds the target) may never call back, and the
// program goes on and ends normally after they are collected.
let calls = 0;
function untyped(): void {
  const o: any = {};
  const fr = new FinalizationRegistry(() => {
    calls += o === undefined ? 0 : 1;
  });
  o.fr = fr;
  fr.register(o, 1);
}
function typed(): void {
  const o: { fr: FinalizationRegistry<number> | null } = { fr: null };
  const fr = new FinalizationRegistry((h: number) => {
    calls += o.fr === null ? 0 : h;
  });
  o.fr = fr;
  fr.register(o, 1);
}
for (let i = 0; i < 3; i++) {
  untyped();
  typed();
}
Bun.gc(true);
const after = { n: 1 };
console.log("end", after.n, typeof calls);
