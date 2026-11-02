export const before: string = "b";
console.log("c start");
await Promise.resolve();
Promise.resolve().then(() => console.log("c job"));
console.log("c end");
export const got: number = await Promise.resolve(5);
export const after: string = "a";
