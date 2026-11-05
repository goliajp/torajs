// the promises module is not a global either; importing it binds it
import { writeFile, readFile, unlink } from "fs/promises";

try {
  // @ts-ignore
  await fs_promises.readFile("/etc/hosts");
  console.log("no throw");
} catch (e) {
  console.log(e instanceof ReferenceError, (e as Error).message);
}
const p = "/tmp/torajs-builtin-fs-global-003.txt";
await writeFile(p, "promised");
console.log(await readFile(p, "utf8"));
await unlink(p);
console.log("end");
