console.log("b before");
let n: number = 0;
for (let i = 0; i < 5; i++) {
  await Promise.resolve(i);
  n = n + i;
  console.log("b step", i);
}
console.log("b after", n);
