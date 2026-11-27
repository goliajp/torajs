function host() {
  const h = () => 10;
  const log: number[] = [];
  const mk = (k: number) => ({ m: (...args) => { log.push(args.length); return h() + k + args.length; } });
  const o = mk(1);
  return [o.m(1, 2), o.m(), log.join("|")].join(",");
}
console.log(host());
