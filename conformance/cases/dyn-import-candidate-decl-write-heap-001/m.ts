export let xs: number[] = [1, 2];
export let n: number = 0;
export function rep(): number { xs = [3, 4, 5]; n++; return xs.length; }
export function show(): string { return xs.join(',') + ' ' + n; }
console.log(rep(), show());
