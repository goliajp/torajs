// A program that declares its own top-level `crypto` reads its own.
const crypto = {
  randomUUID(): string {
    return "mine";
  },
};
console.log(crypto.randomUUID());
console.log(typeof crypto);
