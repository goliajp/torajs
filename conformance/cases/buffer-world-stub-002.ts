// The only buffer the program makes comes from TextEncoder; reading it
// through the any lane needs the buffer kernels.
const u: any = new TextEncoder().encode("héllo");
console.log(u.length, u[0], u[1], u[2], u.byteLength);
console.log(u.constructor === Uint8Array, u.constructor.name);
console.log(u, u.buffer.byteLength);
u[0] = 72;
console.log(new TextDecoder().decode(u));
console.log(Array.from(u).join(","));
