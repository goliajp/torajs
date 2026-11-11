// clearTimeout / clearInterval take the number a timer coerces to, or
// that number's canonical decimal spelling, and the two share one list
const say = (s: string) => () => console.log(s);

const a = setTimeout(say("a: never, cleared by +a"), 1);
clearTimeout(+a);
const b = setTimeout(say("b: never, cleared by Number(b)"), 1);
clearTimeout(Number(b));
const c = setInterval(say("c: never, an interval cleared by clearTimeout(+c)"), 1);
clearTimeout(+c);
const d = setTimeout(say("d: never, cleared by its decimal string"), 1);
clearTimeout(String(+d));
const e = setTimeout(say("e: never, cleared by clearInterval(e)"), 1);
clearInterval(e);

// not the number's canonical spelling, or not a timer's number at all
const f = setTimeout(say("f: runs (' n ' is not canonical)"), 1);
clearTimeout(" " + +f + " ");
const g = setTimeout(say("g: runs ('n.0' is not canonical)"), 1);
clearTimeout(+g + ".0");
const h = setTimeout(say("h: runs ('0n' is not canonical)"), 1);
clearTimeout("0" + +h);
const i = setTimeout(say("i: runs (n + 0.5 is no timer)"), 1);
clearTimeout(+i + 0.5);
const j = setTimeout(say("j: runs (-n is no timer)"), 1);
clearTimeout(-+j);
clearTimeout(123456);
clearTimeout(0);

// a timer set after the first clear by number is found by number too
const k = setTimeout(say("k: never"), 1);
clearTimeout(+k);

// an interval clears itself by number from its own callback
let n = 0;
const iv = setInterval(() => {
  n++;
  console.log("tick", n);
  if (n === 3) clearInterval(+iv);
}, 2);
