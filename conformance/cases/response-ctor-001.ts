// A Response the program constructs: the status, statusText and
// headers of its init, ok from the status, a string body read once by
// text() or json(), the content type a string body brings, and the
// static json() and error(). Nothing is requested. The expected output
// is node's: bun adds no content type to a string body, adds a charset
// to Response.json's, and takes a body with status 204 and a statusText
// holding a line feed, where the Fetch Standard (§6.5, "initialize a
// response" and "extract a body") says otherwise.

function attempt(label: string, f: () => any): void {
  try {
    console.log(label, f());
  } catch (e: any) {
    console.log(label, e.name, e instanceof Error);
  }
}

async function main(): Promise<void> {
  const r = new Response("hello", {
    status: 201,
    statusText: "Made",
    headers: { "X-One": "1" },
  });
  console.log(r.status, r.ok, r.statusText, r.type, r.url === "", r.redirected);
  console.log(r.headers.get("x-one"), r.headers.get("content-type"));
  console.log(r.bodyUsed, r instanceof Response, typeof Response, Response.length);
  console.log(await r.text(), r.bodyUsed);
  await r.text().then(
    (t: string) => console.log("read twice", t),
    (e: any) => console.log("read twice", e.name),
  );

  const empty = new Response();
  console.log(empty.status, empty.ok, empty.statusText === "", empty.body);
  console.log(JSON.stringify(await empty.text()), empty.bodyUsed);
  console.log(new Response(null, { status: 404 }).ok, new Response(undefined, { status: 599 }).ok);

  const typed = new Response("{\"a\":[1,2]}", { headers: [["content-type", "application/json"]] });
  console.log(typed.headers.get("content-type"));
  const v: any = await typed.json();
  console.log(v.a.length, v.a[1]);

  const j = Response.json({ n: 3, s: "x" }, { status: 202 });
  console.log(j.status, j.headers.get("content-type"));
  console.log(await j.text());

  const c = new Response("copy", { headers: { a: "1" } });
  const d = c.clone();
  c.headers.set("a", "2");
  console.log(await c.text(), await d.text(), d.headers.get("a"));
  attempt("clone used", () => c.clone());

  const err = Response.error();
  console.log(err.type, err.status, err.ok, err.statusText === "");

  attempt("status 99", () => new Response("x", { status: 99 }));
  attempt("status 600", () => new Response("x", { status: 600 }));
  attempt("status 204 body", () => new Response("x", { status: 204 }));
  console.log(new Response(null, { status: 204 }).status);
  attempt("bad statusText", () => new Response("x", { statusText: "a\nb" }));
  attempt("bad header", () => new Response("x", { headers: { "a b": "1" } }));
  attempt("bad json", () => Response.json(undefined));

  await new Response("not json").json().then(
    (x: any) => console.log("parsed", x),
    (e: any) => console.log("parse", e.name),
  );
  const n = new Response(12345);
  console.log(await n.text(), n.headers.get("content-type"));
}

main();
