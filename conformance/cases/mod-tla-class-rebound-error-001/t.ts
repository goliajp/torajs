// `Error` here is this module's own binding, whose value a call makes:
// the class over it cannot be defined ahead of the module's statements
function base(): any {
  return class {
    tag(): string {
      return "mine";
    }
  };
}
const Error: any = base();
export class E extends Error {
  own(): string {
    return "E";
  }
}
await 0;
export const e: any = new E();
console.log("t", e.tag(), e.own(), e instanceof globalThis.Error);
