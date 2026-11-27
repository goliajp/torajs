// a catch binding shares its name with an array elsewhere; what it
// holds is the thrown value, which is not iterable
const e: number[] = [1, 2];
function h(): void {
  const out: any[] = [0];
  try {
    try { throw { length: 2, 0: 5, 1: 6 }; } catch (e) { out.push(...e); }
  } catch (z) { console.log("not iterable", z instanceof TypeError); }
  console.log(out.length);
}
h();
console.log(e.length);
