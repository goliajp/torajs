// §10.2.11 step 27 — a function body's own typed `var` is undefined
// until its declaration runs, read directly or through a nested
// function called early
function body(): string {
  const r = typeof z + ":" + z;
  var z: string = "zz";
  return r + " " + z;
}
function body2(): string {
  function pk(): string { return typeof w + ":" + w + ":" + (w + 1); }
  function pb(): string { return typeof t + ":" + t; }
  const r = pk() + " " + pb();
  var w: number = 4;
  var t: boolean = false;
  return r + " " + pk() + " " + pb();
}
console.log(body());
console.log(body2());
