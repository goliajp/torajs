// A for-of over an iterator whose `next()` answers a class type that
// holds an instance of another class laying `value` and `done` out in
// another order steps by the instance's own fields.
class Step {
  value = 0;
  done = false;
}
class Back {
  done = false;
  value = 0;
}
class It {
  i = 0;
  next(): Step {
    const b = new Back();
    b.value = this.i * 10;
    b.done = this.i >= 3;
    this.i++;
    const s: Step = b;
    return s;
  }
  [Symbol.iterator]() {
    return this;
  }
}
let out = "";
for (const v of new It()) out += String(v) + ",";
console.log(out);

class SStep {
  value = "";
  done = false;
}
class SBack {
  done = false;
  value = "";
}
class SIt {
  i = 0;
  next(): SStep {
    const b = new SBack();
    b.value = "v" + String(this.i);
    b.done = this.i >= 1000;
    this.i++;
    const s: SStep = b;
    return s;
  }
  [Symbol.iterator]() {
    return this;
  }
}
let n = 0;
let last = "";
for (const v of new SIt()) {
  n += v.length;
  last = v;
  if (n > 3000) break;
}
console.log(n, last);
