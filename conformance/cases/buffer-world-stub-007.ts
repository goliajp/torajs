// Output only through typed numbers and strings while an any array is
// read and dropped: the per-tag printers are stubbed, and the buffer
// kernels' stubs leave the three buffer printers to that batch.
const a: any = [1, 2, 3];
let n = 0;
for (let i = 0; i < 3; i++) n += a[i] as number;
const total: number = n;
console.log(total);
console.log("done");
