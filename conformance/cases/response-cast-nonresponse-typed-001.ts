const vals: any[] = [42, "s", true, new Response("hi", { status: 201 })];
for (const v of vals) {
  const r = v as Response;
  const b: boolean = r.ok;
  const n: number = r.status;
  const s = r.statusText;
  console.log(b, n + 1, s, r.status === 201);
  if (r.ok) console.log("ok");
  else console.log("not ok");
  try {
    console.log(r.type.length);
  } catch (e) {
    console.log("threw", e instanceof TypeError);
  }
}
