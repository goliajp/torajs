// every assignment to an imported process binding throws a TypeError
// (§16.2.1.6.2: an import binding is immutable), whatever shape the
// assignment takes
import { argv, env, platform } from "node:process";

function threw(f: () => void): string {
  try {
    f();
    return "no throw";
  } catch (e) {
    return e instanceof TypeError ? "TypeError" : "other";
  }
}

console.log(threw(() => { platform = "x"; }));
console.log(threw(() => { [argv] = [[] as string[]]; }));
console.log(threw(() => { ({ env } = { env: {} as any }); }));
console.log(threw(() => { for (argv of [[] as string[]]) {} }));
console.log(platform === process.platform, argv.length === process.argv.length);
console.log(env.HOME === process.env.HOME);
