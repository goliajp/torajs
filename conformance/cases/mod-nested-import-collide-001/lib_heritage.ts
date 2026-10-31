import { Base as helper } from "./dep.ts";
export class X extends helper {
  more(): string {
    return this.tag() + "+x";
  }
}
export function q(helper: number) {
  return helper + 1;
}
