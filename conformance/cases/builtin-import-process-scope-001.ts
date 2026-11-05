// an imported process member read under a rename, from a nested
// function and from closures, and under a block binding of the same name
import { argv as A, env as E, platform, stderr } from "node:process";
import { argv } from "process";

console.log(typeof A, typeof E, typeof platform, typeof stderr);
console.log(A.length === process.argv.length, A[0] === process.argv[0]);
console.log(E.HOME === process.env.HOME, E.TORAJS_CONF_NO_SUCH_VAR === undefined);

function outer(): boolean {
  function inner(): string {
    return platform;
  }
  return inner() === process.platform && argv.length === process.argv.length;
}
console.log(outer());

const later = () => () => A[0] === process.argv[0] && E.HOME === process.env.HOME;
console.log(later()());

{
  const argv = 5;
  const platform = "shadowed";
  console.log(argv + 1, platform);
}
console.log(typeof argv, platform === process.platform);
stderr.write("stderr through a named import\n");
