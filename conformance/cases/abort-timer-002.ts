// the milliseconds argument converts as [EnforceRange] unsigned long long
const vals: any[] = [-1, NaN, Infinity, -Infinity, 2 ** 64, 2 ** 53, "5", 1.7, null, true, "x"];
for (const v of vals) {
  try {
    const t = AbortSignal.timeout(v);
    console.log("ok", String(v), t.aborted);
  } catch (e: any) {
    console.log("throw", String(v), e.name, e.message);
  }
}
