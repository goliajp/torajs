// crypto.randomUUID answers a version-4 UUID: 36 lowercase hex digits
// and dashes, version nibble 4, variant 10.
const id = crypto.randomUUID();
console.log(typeof id);
console.log(id.length);
console.log(/^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/.test(id));
console.log(id === crypto.randomUUID());
const seen = new Set<string>();
for (let i = 0; i < 100; i++) {
  seen.add(crypto.randomUUID());
}
console.log(seen.size);
console.log(typeof crypto);
function inner(): string {
  return crypto.randomUUID();
}
console.log(inner().length);
