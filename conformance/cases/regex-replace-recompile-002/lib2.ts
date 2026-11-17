export const re = /(a)2?/;
export function g(s: string): string {
  return s.replace(re, (m: string, p1: string) => m + p1);
}
