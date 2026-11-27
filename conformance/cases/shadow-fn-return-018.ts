const h = () => 10;
const mk = (log) => new Proxy({}, {
  get: (target, key, receiver) => (...args) => { log.push(String(key)); return h() + args.length; },
});
const log = [];
const p: any = mk(log);
console.log(p.foo(1, 2, 3), p.bar(), log.join("|"));
