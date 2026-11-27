const tag = String(process.argv.length);
let sa = "a" + tag + "-long-enough-to-be-heap-allocated";
let sb = "b" + tag + "-long-enough-to-be-heap-allocated";
const sel = process.argv.length < 99;
const s = sel ? sa : sb;
sa = "z" + tag;
sb = "y" + tag;
const junk = "q" + tag + "-xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx";
function rd() { return "[" + s + "]"; }
console.log(rd(), sa, sb, junk);
console.log(rd());
