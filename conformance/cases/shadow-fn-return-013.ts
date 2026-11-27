const wrap = (log) => ({
  get: (target, key) => (...args) => {
    log.push(String(key) + args.length);
    return args[0];
  },
});
const log = [];
const h = wrap(log);
console.log(h.get({}, "k")(7, 8));
console.log(log.join(","));
