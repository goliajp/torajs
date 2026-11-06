// a read in a function runs on every call
function count(): number {
  return process.argv.length;
}
console.log(count() === count(), count() >= 2);
