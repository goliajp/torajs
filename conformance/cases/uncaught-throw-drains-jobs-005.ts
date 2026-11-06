// rejections left unhandled while the queue a throw out of the top
// level left is running (§9.5) are not reported ahead of that throw.
// Measured 2026-11-04 with the module as .mjs: node 26.2.0 reports only
// "top" once the jobs ran and ends with 1, before its unhandled
// rejection check reaches "rej" or "from reaction"; bun 1.4.4 reports
// "rej", then "from reaction", then "top". The report follows node:
// "top" alone, exit 1
//
// exit-code: 1
Promise.reject(new Error("rej"));
Promise.resolve().then((): void => {
  console.log("then1");
  throw new Error("from reaction");
});
Promise.resolve().then((): void => console.log("then2"));
console.log("body");
throw new Error("top");
