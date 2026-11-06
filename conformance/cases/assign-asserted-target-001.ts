// `++` / `--` through a type assertion update the reference under it:
// `as`, `<T>` and the non-null `!` around a name, a property and an
// element are all the bare reference at run time.

let k = 1;
(k as any)++;
++(k as any);
(<any>k)--;
console.log(k);

let u: number | undefined = 10;
u!++;
--u!;
console.log(u);

const o: { x: number } = { x: 1 };
(o.x as any)++;
--(o.x as any);
const old = (o["x"] as number)++;
console.log(o.x, old);

const a: number[] = [1, 2, 3];
(a[1] as any)++;
a[2]!--;
console.log(a.join(","));
