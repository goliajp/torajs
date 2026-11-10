// crypto.subtle.digest reads every BufferSource form: an ArrayBuffer,
// a typed array (only its own window of the buffer), a DataView; the
// bytes are copied at the call, so a later write does not change the
// result.
function hex(buf: ArrayBuffer): string {
  return Array.from(new Uint8Array(buf))
    .map((b: number) => b.toString(16).padStart(2, "0"))
    .join("");
}

async function main(): Promise<void> {
  const whole = new TextEncoder().encode("xxabcyy");
  const ab = new TextEncoder().encode("abc").buffer;
  console.log(hex(await crypto.subtle.digest("SHA-256", ab)));
  console.log(hex(await crypto.subtle.digest("SHA-256", whole.subarray(2, 5))));
  console.log(hex(await crypto.subtle.digest("SHA-256", new DataView(whole.buffer, 2, 3))));
  const u16 = new Uint16Array([0x6261, 0x0063]);
  console.log(hex(await crypto.subtle.digest("SHA-256", u16)));
  const data = new TextEncoder().encode("abc");
  const p = crypto.subtle.digest("SHA-256", data);
  data[0] = 0x7a;
  console.log(hex(await p));
  // §14.3.5 copies the bytes (step 2) before it normalizes the algorithm
  // (step 3), so a name getter that writes the data does not change the
  // hash; bun 1.4.4 reads the bytes after it and answers the hash of "zbc"
  const late = new TextEncoder().encode("abc");
  const alg = {
    get name(): string {
      late[0] = 0x7a;
      return "SHA-256";
    },
  };
  console.log(hex(await crypto.subtle.digest(alg, late)));
  console.log(Object.keys(crypto).length);
}
main();
