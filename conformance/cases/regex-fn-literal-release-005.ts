// A regex literal used in a finally block, on the normal path, on a
// return through the finally and on a throw through it.

function viaFinally(mode: number): string {
  let out = "";
  try {
    if (mode === 1) return "ret";
    if (mode === 2) throw new Error("boom");
    out = "body";
  } finally {
    out = out + "+" + /fin(\d)?/.test("final") + ":" + "a1b2".replace(/\d/g, "#");
  }
  return out;
}

function retLiteralInFinally(): RegExp {
  try {
    return /t/g;
  } finally {
    /u/.test("u");
  }
}

for (let i = 0; i < 3; i = i + 1) {
  for (let mode = 0; mode < 3; mode = mode + 1) {
    try {
      console.log(viaFinally(mode));
    } catch (e) {
      console.log("caught", (e as Error).message);
    }
  }
  const r = retLiteralInFinally();
  console.log(r.source, r.test("tt"), r.lastIndex);
}
