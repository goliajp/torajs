// @@dispose is GetMethod("return") then Call: from suspended-yield the
// close runs while the helper is executing, so a next() / return()
// re-entered from the underlying's return() throws; before the first
// step nothing resumes and the re-entered calls answer done
function probe(label: string, step: boolean) {
  let h: any;
  const seen: string[] = [];
  const src = {
    next() {
      return { done: false, value: 1 };
    },
    return() {
      for (const m of ["next", "return"]) {
        try {
          const r = h[m]();
          seen.push(m + ":" + r.done);
        } catch (e) {
          seen.push(m + ":" + (e as any).constructor.name);
        }
      }
      return {};
    },
  };
  h = Iterator.from(src).map((x: any) => x);
  if (step) h.next();
  const r = h[Symbol.dispose]();
  console.log(label, r, seen.join(","));
  console.log(label, "after", JSON.stringify(h.next()));
}
probe("map started", true);
probe("map fresh", false);
