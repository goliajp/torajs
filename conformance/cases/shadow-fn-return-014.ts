const counter = (seen) => ({
  get: () => function (...args: any[]) {
    seen.push(args.length);
    return args.join("-");
  },
});
const seen = [];
const c = counter(seen);
console.log(c.get()(1, 2, 3));
console.log(c.get()());
console.log(seen.join(","));
