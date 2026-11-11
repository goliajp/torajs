export function twice(a: number): number;
export function twice(a: string): string;
export function twice(a: any): any {
  return a + a;
}
export const v = (console.log("init"), 1);
