// an iterator helper's return() resumes a helper that already stepped,
// so a next() / return() re-entered from the close sees it executing;
// before the first step there is nothing to resume
function probe(label: string, step: boolean) {
  let it: any;
  const seen: string[] = [];
  const src = {
    next() {
      return { done: false, value: 1 };
    },
    return() {
      for (const m of ["next", "return"]) {
        try {
          const r = it[m]();
          seen.push(m + ":" + r.done);
        } catch (e) {
          seen.push(m + ":" + (e as any).constructor.name);
        }
      }
      return {};
    },
  };
  it = Iterator.zip([src]);
  if (step) it.next();
  const r = it.return();
  console.log(label, r.done, seen.join(","));
}
probe("zip started", true);
probe("zip fresh", false);

let mapped: any;
const base = {
  next() {
    return { done: false, value: 2 };
  },
  return() {
    try {
      mapped.next();
      console.log("map re-entry answered");
    } catch (e) {
      console.log("map re-entry", (e as any).constructor.name);
    }
    return {};
  },
};
mapped = Iterator.from(base).map((x: number) => x * 3);
console.log(mapped.next().value);
console.log(mapped.return().done);
