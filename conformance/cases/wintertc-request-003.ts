// Request bodies of the other BodyInit kinds (Fetch §5.2 "extract a
// body"): a Blob gives its bytes and its type, a FormData its
// multipart/form-data encoding (HTML §4.10.21.8: line breaks in names
// and string values normalized to CRLF, a quote, CR or LF in a name or
// file name percent-encoded) under a boundary the implementation
// chooses; blob() answers the body as a Blob typed with the
// Content-Type, and a body is read once.
async function main(): Promise<void> {
  const b = new Request("http://a/", { method: "POST", body: new Blob(["ab"], { type: "Text/X" }) });
  console.log(b.headers.get("content-type"), await b.text());
  const nb = new Request("http://a/", { method: "POST", body: new Blob(["q"]) });
  console.log(nb.headers.get("content-type"));
  const blob = await new Request("http://a/", { method: "POST", body: "xyz" }).blob();
  console.log(blob instanceof Blob, blob.size, blob.type, await blob.text());
  const fd = new FormData();
  fd.append("k\n", "v\r\nw\n");
  fd.append("f", new Blob(["F"], { type: "a/b" }), "n\".txt");
  const f = new Request("http://a/", { method: "POST", body: fd });
  const ct = f.headers.get("content-type") as string;
  const boundary = ct.slice(ct.indexOf("boundary=") + 9);
  console.log(ct.startsWith("multipart/form-data; boundary="), boundary.length > 0);
  console.log(JSON.stringify((await f.text()).split(boundary).join("BOUNDARY")));
  const used = new Request("http://a/", { method: "POST", body: "z" });
  await used.blob();
  try {
    await used.blob();
  } catch (e) {
    console.log("again", (e as Error).name, used.bodyUsed);
  }
}
main();
