export function inner(a: string): string {
  return a.toUpperCase();
}

export const arrow = (n: number) => n - 1;

export class Box {
  v: number;
  constructor(v: number) {
    this.v = v;
  }
}
