// crypto.subtle.digest rejects instead of throwing: an unknown
// algorithm name is a NotSupportedError DOMException, a dictionary
// without a name and data that is no BufferSource are TypeErrors.
async function attempt(label: string, alg: any, data: any): Promise<void> {
  let p: Promise<any>;
  try {
    p = crypto.subtle.digest(alg, data);
  } catch (e) {
    console.log(label, "threw synchronously");
    return;
  }
  try {
    await p;
    console.log(label, "resolved");
  } catch (e: any) {
    console.log(label, e instanceof Error, e.name);
  }
}

async function main(): Promise<void> {
  const data = new Uint8Array([1, 2, 3]);
  await attempt("unknown", "MD5", data);
  await attempt("no-dash", "SHA256", data);
  await attempt("no-name", {}, data);
  await attempt("string-data", "SHA-256", "abc");
  await attempt("number-data", "SHA-256", 3);
  await attempt("array-data", "SHA-256", [1, 2, 3]);
  await attempt("undefined-data", "SHA-256", undefined);
  await attempt("symbol-alg", Symbol("x"), data);
  // the data conversion comes before the algorithm is normalized
  await attempt("both", "MD5", "abc");
}
main();
