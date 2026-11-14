// A program that declares its own URLSearchParams class still hands a
// URL's searchParams, an instance of the platform class, to a Request as
// a URLSearchParams body (Fetch §5.2 "extract a body").
class URLSearchParams {
  size = 0;
}
async function main(): Promise<void> {
  const r = new Request("http://a/", { method: "POST", body: new URL("http://a/?x=1").searchParams });
  console.log(r.headers.get("content-type"));
  console.log(await r.text(), new URLSearchParams().size);
}
main();
