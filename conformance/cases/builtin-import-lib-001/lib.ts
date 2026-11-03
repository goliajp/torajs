import { existsSync, readFileSync, unlinkSync, writeFileSync } from "fs";
import { readFile } from "node:fs/promises";

export function present(p: string): boolean {
  return existsSync(p);
}

export function save(p: string, s: string): void {
  writeFileSync(p, s);
}

export function drop(p: string): void {
  unlinkSync(p);
}

export { readFileSync as read, readFile };
