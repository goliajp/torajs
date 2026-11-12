// a value asserted out of `any` into a heap type, consumed by the
// language's other readers: iteration, destructuring, spread, template
// text, Object.keys, a Date method, an optional call, a join
// whose sides lower alike, and a binding the assertion keeps alive
const u: any = process.argv.length > 100 ? 1 : undefined;
const cm = u as Map<string, number>;
const cs = u as Set<number>;
const ca = u as number[];
const cd = u as Date;

console.log(cm?.size === undefined, cs?.has(1) === undefined, ca?.length === undefined);
console.log(cm?.get("k"), cd?.getTime(), `${cm} ${cs} ${ca}`);
for (const p of [cm, cs, ca]) console.log(p === undefined, typeof p);
try {
  for (const x of ca) console.log(x);
} catch (e) {
  console.log("for-of", e instanceof TypeError);
}
try {
  const [first] = ca;
  console.log(first);
} catch (e) {
  console.log("destructure", e instanceof TypeError);
}
try {
  console.log([...cs].length);
} catch (e) {
  console.log("spread", e instanceof TypeError);
}
try {
  console.log(Object.keys(cm).length);
} catch (e) {
  console.log("keys", e instanceof TypeError);
}

const dbox: any = new Date(0);
const live = dbox as Date;
console.log(live.getTime(), live?.getTime());

function joins(): void {
  const a = cm ?? new Map<any, any>();
  console.log(a.size, a instanceof Map);
  const b = cm ?? new Map<string, number>([["z", 3]]);
  console.log(b.get("z"), b.size);
  const c = cs ?? "str";
  console.log(c, typeof c);
  const xs = [{ x: 1 }];
  const e = xs.find((o) => o.x === 9) ?? { x: 0 };
  console.log(e.x);
}
joins();

let lm = new Map<string, number>([["a", 1]]) as Map<string, number>;
lm = u as Map<string, number>;
function readsAssigned(): void {
  console.log(lm === undefined, typeof lm);
}
readsAssigned();

function shadows(): void {
  {
    const cm = new Map<string, number>([["s", 2]]);
    console.log(cm.get("s"), cm?.size);
  }
  console.log(cm === undefined);
}
shadows();

let box: any = new Map<string, number>([["k", 7]]);
let back = box as Map<string, number>;
let sbox: any = new Set<number>([1, 2]);
let sback = sbox as Set<number>;
const holder = { m: new Map<string, number>([["h", 1]]) };
let hm = holder.m as Map<string, number>;
function release(): void {
  box = null;
  sbox = null;
  holder.m = new Map<string, number>();
}
function stillHeld(): void {
  console.log(back.get("k"), back.size, sback.has(2), sback.size, hm.get("h"));
}
release();
stillHeld();

const xs: string[] = JSON.parse('["a","bb","ccc"]') as string[];
const ns = JSON.parse("[1.5,2,3]") as number[];
function decoded(): void {
  let n = 0;
  for (const x of xs) n += x.length;
  console.log(n, xs[1].toUpperCase(), ns[0] + ns[2], typeof ns[1]);
}
decoded();

function retMap(): Map<string, number> {
  return u;
}
const rm = retMap();
console.log(rm === undefined, typeof rm, rm ?? "ret fallback");
