const self = { tag: "lib" };
export const other = { self: 1 };
export function libSelf(): string {
  return self.tag;
}
