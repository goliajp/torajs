import { log } from "./log.ts";

export let s: string = "a";
export let k: number = 1;
log.push("a " + s + " " + k);
[s] = ["b"];
({ k } = { k: 2 });
log.push("a done " + s + " " + k);
export function read(): string {
  return s + " " + k;
}
