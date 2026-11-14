// A Request body that is a URLSearchParams the program only reaches
// through a URL's searchParams (Fetch §5.2 "extract a body"): its
// serialization is the body, under Content-Type
// application/x-www-form-urlencoded;charset=UTF-8.
async function main(): Promise<void> {
  const u = new URL("http://a/?x=1&y=a b");
  const r = new Request("http://a/", { method: "POST", body: u.searchParams });
  console.log(r.headers.get("content-type"));
  console.log(await r.text());
}
main();
