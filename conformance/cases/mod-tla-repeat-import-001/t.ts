await 1;
await 2;
export default await Promise.resolve(42);

export const y = await 39;
export const x = await "named";
export const p: Promise<string> = Promise.resolve("unwrapped resolution");
export const q: Promise<string> = Promise.reject("unwrapped rejection");
q.catch(() => {});

if (false) {
  await Promise.reject(42);
}
