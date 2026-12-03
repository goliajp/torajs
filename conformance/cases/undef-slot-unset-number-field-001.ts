// A `number` field left unset reads undefined through every route the
// compiler tracks: a direct read, arithmetic, and a read copied to a local.
class Acc {
  total: number;
  label: string = "acc";
}
const k = new Acc();
const t = k.total;
console.log(t === undefined, typeof t, k.total === undefined);
console.log(Number.isNaN(k.total + 1));
const arr = [new Acc(), new Acc()];
let sum = 0;
for (const x of arr) sum += x.total === undefined ? 1 : x.total;
console.log(sum);
k.total = 5;
console.log(k.total + 1);
