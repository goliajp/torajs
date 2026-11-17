export const re = /(a)/;
export function f(s: string): string {
  return s.replace(re, (m: string, p1: string) => m + p1);
}
