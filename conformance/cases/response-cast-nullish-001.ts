for (const v of [null, undefined] as any[]) {
  const r = v as Response;
  try { console.log(r.status); } catch (e) { console.log("threw", e instanceof TypeError); }
}
