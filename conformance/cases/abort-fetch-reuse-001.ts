// One signal serves several fetches in turn: each settles with its
// response, aborting the signal afterwards touches none of them, and a
// fetch given the aborted signal rejects with its reason. A host whose
// runtime fetches only through a blocking client (linux) skips the
// requests.
import http from "node:http";

const server = http.createServer((req, res) => {
  res.end("ok " + req.url);
});

async function probe(port: number): Promise<void> {
  const base = "http://127.0.0.1:" + port;
  const c = new AbortController();
  const got: string[] = [];
  for (let i = 0; i < 3; i++) {
    const r = await fetch(base + "/" + i, { signal: c.signal });
    got.push(await r.text());
  }
  console.log(got.join(", "));
  c.abort();
  console.log("aborted", c.signal.aborted);
  try {
    await fetch(base + "/late", { signal: c.signal });
    console.log("late fulfilled");
  } catch (e: any) {
    console.log("late rejected", e.name);
  }
}

if (process.platform === "linux") {
  console.log("request skipped");
} else {
  server.listen(0, "127.0.0.1", () => {
    const addr: any = server.address();
    probe(addr.port).then(() => server.close());
  });
}
