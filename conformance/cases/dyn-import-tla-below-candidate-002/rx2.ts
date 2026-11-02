console.log("rx2 start");
await Promise.resolve();
export const rxv: number = await Promise.reject(new RangeError("rx2 failed"));
