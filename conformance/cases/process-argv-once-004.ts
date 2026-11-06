// a read in a loop runs more than once
const lens: number[] = [];
for (let i = 0; i < 3; i++) {
  lens.push(process.argv.length);
}
console.log(lens.length, lens[0] === lens[2]);
