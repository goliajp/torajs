const u: any = 42;
const r = u as Response;
try {
  console.log(r.status);
} catch (e) {
  console.log("threw", e instanceof TypeError);
}
