export function kind(): string {
  return typeof performance;
}
export function nowOk(): boolean {
  return performance.now() >= 0 && performance.timeOrigin > 1e12;
}
export function tag(): string {
  return String(performance);
}
