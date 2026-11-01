import { log } from "./log.ts";

log.push("c");
export const v = 2;
export function later(): Promise<any> {
  return import("./x.ts");
}
