// An object literal argument may leave out an optional member; the
// callee reads it as undefined and narrows it before use.
type Args = {
  re: RegExp;
  name: string;
  hits: string[];
  misses?: string[];
};

function check(args: Args): void {
  const re: RegExp = args.re;
  const hits: string[] = args.hits;
  console.log(args.name, re.test(hits.join("")));
  const misses: string[] | undefined = args.misses;
  if (!misses) {
    console.log(args.name, "no misses", misses);
    return;
  }
  console.log(args.name, re.test(misses.join("")), misses.length);
}

check({ re: /^a+$/, name: "one", hits: ["a", "aa"] });
check({ re: /^a+$/, name: "two", hits: ["a"], misses: ["b", "c"] });
