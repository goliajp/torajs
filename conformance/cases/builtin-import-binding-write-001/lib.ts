import { existsSync } from "fs";

export function tryWrite(): string {
  try {
    existsSync = (p: string) => true;
    return "no throw";
  } catch (e) {
    return e instanceof TypeError ? "TypeError" : "other";
  }
}

export function still(p: string): boolean {
  return existsSync(p);
}
