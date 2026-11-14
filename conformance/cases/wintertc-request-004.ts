// Request bodies in a program without Blob (Fetch §5.2 "extract a
// body"): a URLSearchParams gives its serialization as
// application/x-www-form-urlencoded;charset=UTF-8, a FormData of string
// entries its multipart/form-data encoding, and an explicit
// Content-Type header is kept over the one the body implies.
async function main(): Promise<void> {
  const p = new Request("http://a/", { method: "POST", body: new URLSearchParams({ a: "1 2", b: "é" }) });
  console.log(p.headers.get("content-type"), await p.text());
  const kept = new Request("http://a/", {
    method: "POST",
    body: new URLSearchParams("x=1"),
    headers: [["content-type", "text/y"]],
  });
  console.log(kept.headers.get("content-type"), await kept.text());
  const fd = new FormData();
  fd.append("a", "1");
  fd.append("b\r", "2\r");
  const f = new Request("http://a/", { method: "PUT", body: fd });
  const ct = f.headers.get("content-type") as string;
  const boundary = ct.slice(ct.indexOf("boundary=") + 9);
  console.log(JSON.stringify((await f.text()).split(boundary).join("BOUNDARY")));
}
main();
