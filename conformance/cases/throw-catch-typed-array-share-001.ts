// A catch parameter written with an array type whose elements the
// thrown array's elements match binds that array itself: the two are
// one object, and a write through either shows through the other.

function same(a: any, b: any): boolean {
  return a === b;
}

const nums = [1, 2];
try { throw nums; } catch (e: number[]) {
  console.log("number[]", same(e, nums));
  e.push(3);
  nums[0] = 10;
  console.log(e.length, nums.length, e[0], nums[2]);
}

const strs = ["a"];
try { throw strs; } catch (e: string[]) {
  console.log("string[]", same(e, strs));
  e[0] = "b";
  strs.push("c");
  console.log(e.length, strs.length, strs[0], e[1]);
}

const objs = [{ v: 1 }];
try { throw objs; } catch (e: { v: number }[]) {
  console.log("{v:number}[]", same(e, objs));
  e[0].v = 5;
  e.push({ v: 7 });
  console.log(e.length, objs.length, objs[0].v, objs[1].v + 1);
}

let kept: number[] = [];
const outer = [4, 5];
try { throw outer; } catch (e: number[]) { kept = e; }
outer.push(6);
console.log("kept", same(kept, outer), kept.length, kept[2] + 1);

let total = 0;
for (let i = 0; i < 5000; i++) {
  const xs = [i, i + 1];
  try { throw xs; } catch (e: number[]) {
    e.push(1);
    total += e.length + e[0];
  }
}
console.log("loop", total);
