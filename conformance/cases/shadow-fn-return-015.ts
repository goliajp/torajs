function host() {
  const h = () => 10;
  const mk = (k: number) => function (this: any, x) { return h() + k + x + this.v; };
  const f = mk(1);
  return [f.call({ v: 100 }, 5), typeof f].join(",");
}
console.log(host());
