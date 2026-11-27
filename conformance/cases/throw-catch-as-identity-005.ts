// A closure that catches and stores into an outer binding, and a
// destructuring assignment out of an object literal, keep the caught
// array's identity.
const xs = [10, 20, 30];

let top: number[] = [];
const grab = () => { try { throw xs; } catch (e) { top = e as number[]; } };
grab();
top.push(1);
console.log(xs.length, top === xs);

function run(): void {
  let inner: number[] = [];
  const g = () => { try { throw xs; } catch (e) { inner = e as number[]; } };
  g();
  inner.push(2);
  console.log(xs.length, inner === xs);
}
run();

let k: number[] = [];
try { throw xs; } catch (e) { ({ k } = { k: e as number[] }); }
k.push(3);
console.log(xs.length, k === xs);
