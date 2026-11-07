// A class constructed through a value (`const Q = SP; new Q(s)`) runs
// its factory's all-any twin. The twin hands the string argument to a
// typed private method, whose `split` off the any value meets a typed
// `string[]` binding: the copy takes owned strings for the split's
// views, which live in the split's own block (§22.1.3.23 returns an
// array of strings).
class SP {
  #names: string[];
  #values: string[];
  constructor(init?: string) {
    this.#names = [];
    this.#values = [];
    if (init !== undefined) {
      this.#read(init.startsWith("?") ? init.slice(1) : init);
    }
  }
  #read(query: string): void {
    const names: string[] = [];
    const values: string[] = [];
    const seqs: string[] = query.split("&");
    let k = 0;
    while (k < seqs.length) {
      const seq = seqs[k];
      k++;
      if (seq === "") {
        continue;
      }
      const eq = seq.indexOf("=");
      if (eq < 0) {
        names.push(decodeURIComponent(seq));
        values.push("");
      } else {
        names.push(decodeURIComponent(seq.slice(0, eq)));
        values.push(decodeURIComponent(seq.slice(eq + 1)));
      }
    }
    this.#names = names;
    this.#values = values;
  }
  get size(): number {
    return this.#names.length;
  }
  get(name: string): string | null {
    for (let i = 0; i < this.#names.length; i++) {
      if (this.#names[i] === name) {
        return this.#values[i];
      }
    }
    return null;
  }
  toString(): string {
    let out = "";
    for (let i = 0; i < this.#names.length; i++) {
      if (i > 0) {
        out += "&";
      }
      out += encodeURIComponent(this.#names[i]) + "=" + encodeURIComponent(this.#values[i]);
    }
    return out;
  }
}
const Q = SP;
const p = new Q("a=1&b=2");
console.log(p.toString(), p.get("a"), p.size);
const y: any = new Q("x=1");
console.log(y.toString(), y.get("x"), y.size, y instanceof SP);
const z: any = new Q("?k=%20v&flag&&");
console.log(z.toString(), z.get("flag"), z.size);
const d = new SP("m=3");
console.log(d.toString(), d instanceof SP);

function firstPair(q: any): string {
  const parts: string[] = q.split("&");
  return parts[0] + "|" + parts[0].indexOf("=") + "|" + parts.length;
}
console.log(firstPair("x=1"));
console.log(firstPair("abcdefghijkl=1&mnopqrstuvwxyz=2"));
