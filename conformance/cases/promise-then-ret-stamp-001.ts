// A handler that returns a BigInt, Map or Set settles the derived promise
// with that value (§27.2.2.1), and every reader gets it back as it is:
// an `any` await, a statically typed await, `.finally`, and the
// `Promise.all` / `Promise.allSettled` combinators.

function big() {
  return Promise.resolve(0).then(() => 10n);
}

const a: any = big();
const x = await a;
console.log(x, typeof x);

const c: any = Promise.reject(1).catch(() => 10n);
const y = await c;
console.log(y, typeof y);

const ok: any = Promise.resolve(1).then(
  () => 10n,
  () => 20n,
);
const o = await ok;
console.log(o, typeof o);
const err: any = Promise.reject(1).then(
  () => 10n,
  () => 20n,
);
const e = await err;
console.log(e, typeof e);

const fin: any = big().finally(() => 0);
const f = await fin;
console.log(f, typeof f);

const t = await big();
console.log(t, typeof t);

const pb: Promise<bigint> = Promise.resolve(1).then(() => 10n);
const vb: bigint = await pb;
console.log(vb, typeof vb, vb + 1n);

const pm: Promise<Map<number, number>> = Promise.resolve(1).then((): Map<number, number> => new Map([[1, 2]]));
const vm: Map<number, number> = await pm;
console.log(vm.size, vm.get(1), vm instanceof Map);

const ps: Promise<Set<number>> = Promise.resolve(1).then((): Set<number> => new Set([3]));
const vs: Set<number> = await ps;
console.log(vs.size, vs.has(3), vs instanceof Set);

const xs = await Promise.all([big(), big()]);
console.log(xs[0], typeof xs[0], xs[1] + 1n);
const ys: any = await Promise.all([big()]);
console.log(ys[0], typeof ys[0]);

const rs = await Promise.allSettled([big()]);
const r: any = rs[0];
console.log(r.status, r.value, typeof r.value);
