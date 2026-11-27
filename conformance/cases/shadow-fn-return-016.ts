function host() {
  const h = () => 10;
  const mk = (k: number) => (...args) => h() + k + args.length;
  const f = mk(1);
  return [f(1, 2, 3), f(), typeof f].join(",");
}
console.log(host());
