await Promise.resolve();
export class K {
  v: number = 7;
}
export let n: number = await Promise.resolve(3);
export const c: string = (await Promise.resolve("c")) + n;
export function bump(): void {
  n = n + 1;
}
