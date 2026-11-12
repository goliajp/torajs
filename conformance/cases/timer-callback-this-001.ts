// a function expression passed to a timer reads the Timeout as `this`
const o = {
  n: 7,
  run(): void {
    setTimeout(function (this: any) {
      console.log(typeof this, this === o);
    }, 0);
  },
};
o.run();
setTimeout(function (this: any) {
  console.log(this === undefined ? "undefined" : typeof this);
}, 0);
const t = setTimeout(function (this: any) {
  console.log(this === t);
}, 1);
const i = setInterval(function (this: any) {
  console.log("interval", this === i);
  clearInterval(this);
}, 1);
setImmediate(function (this: any) {
  console.log("immediate", typeof this);
});
