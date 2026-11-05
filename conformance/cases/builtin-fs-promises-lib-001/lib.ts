import fs, { promises as fsPromises } from "node:fs";

export function pathExists(path: string): Promise<boolean> {
  return fsPromises.exists(path);
}

export function pathExistsSync(path: string): boolean {
  return fs.existsSync(path);
}

export const promisesOf = fs.promises;
