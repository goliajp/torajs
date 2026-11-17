const vals: any[] = [42, "s", { status: 5, ok: 1, type: "t" }, true];
for (const v of vals) {
  const r = v as Response;
  try { console.log(String(r.status), String(r.ok), String(r.statusText), String(r.type)); } catch (e) { console.log("threw", e instanceof TypeError); }
}
