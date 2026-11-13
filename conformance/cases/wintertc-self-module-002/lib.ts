export function kind(): string {
  return typeof self;
}
export function isGlobal(): boolean {
  return self === globalThis;
}
export function viaSelf(): number {
  return self.Math.max(3, 4);
}
