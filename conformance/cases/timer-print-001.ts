// a timer coerces to its number and prints as bun prints it
const t = setTimeout(() => console.log("t fired"), 1);
console.log(typeof t);
console.log(+t, Number(t), String(t), `${t}`, t + 1, t + "");
console.log(t);
const iv = setInterval(() => {}, 1);
console.log(iv);
clearInterval(iv);
console.log(iv, +iv);
const u = setTimeout(() => {}, 1);
clearTimeout(u);
console.log(u, +u > +iv);
