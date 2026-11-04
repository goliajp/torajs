console.log("t before");
await Promise.resolve(1);
console.log("t middle");
await Promise.resolve(2);
console.log("t after");
