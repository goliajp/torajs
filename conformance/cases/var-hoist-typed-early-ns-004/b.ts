import * as a from "./a.ts";
export function peek(): string {
  return String(a.flag) + " " + String(a.__nsvar_flag);
}
