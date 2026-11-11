// fetch with an init written as an object literal: the members a
// server-side request has no use for are accepted and left unread, the
// headers of a record are appended in the order its keys enumerate (two
// keys naming one header combine in that order), a value's surrounding
// whitespace is trimmed, a string body gets its text/plain content type
// unless one is given, and a URL input reads as its href. An init held
// in a variable converts the same. The conversions that refuse a request
// reject before anything is sent. A local one-shot server (python3,
// bound to a free port before the program reads it, gone after seven
// requests or 20 s in all) echoes each request's method, path, content
// type, X-B header and body. A host whose runtime has no HTTP client
// (linux) skips the requests.
import { execFileSync } from "node:child_process";

const SERVER = [
  "import os, signal, socket, sys",
  "s = socket.socket()",
  "s.bind(('127.0.0.1', 0))",
  "s.listen(8)",
  "print(s.getsockname()[1])",
  "sys.stdout.flush()",
  "if os.fork() == 0:",
  "    os.setsid()",
  "    fd = os.open(os.devnull, os.O_RDWR)",
  "    for n in (0, 1, 2):",
  "        os.dup2(fd, n)",
  "    signal.alarm(20)",
  "    for _ in range(7):",
  "        c, _ = s.accept()",
  "        data = b''",
  "        while b'\\r\\n\\r\\n' not in data:",
  "            data += c.recv(65536)",
  "        head, _, body = data.partition(b'\\r\\n\\r\\n')",
  "        lines = head.decode('latin-1').split('\\r\\n')",
  "        method, path, _ = lines[0].split(' ')",
  "        h = {}",
  "        for l in lines[1:]:",
  "            k, _, v = l.partition(':')",
  "            h[k.strip().lower()] = v.strip()",
  "        n = int(h.get('content-length', '0'))",
  "        while len(body) < n:",
  "            body += c.recv(65536)",
  "        echo = '%s %s ct=%s xb=%s len=%d ' % (method, path, h.get('content-type', '-'), h.get('x-b', '-'), n)",
  "        out = echo.encode() + body",
  "        c.sendall(b'HTTP/1.1 200 OK\\r\\nContent-Length: ' + str(len(out)).encode() + b'\\r\\nConnection: close\\r\\n\\r\\n' + out)",
  "        c.close()",
  "os._exit(0)",
].join("\n");

async function refused(label: string, p: Promise<Response>): Promise<void> {
  await p.then(
    () => console.log(label, "sent"),
    (e: any) => console.log(label, e.name, e instanceof TypeError),
  );
}

async function probe(): Promise<void> {
  const port = execFileSync("python3", ["-c", SERVER], { encoding: "utf8" }).trim();
  const base = "http://127.0.0.1:" + port;

  const a = await fetch(base + "/a", { mode: "cors", credentials: "omit", keepalive: false });
  console.log(await a.text());
  const b = await fetch(base + "/b", {
    method: "post",
    headers: { "X-B": "1", "x-b": "2", "Content-Type": "application/json" },
    body: JSON.stringify({ k: 1 }),
  });
  console.log(await b.text());
  const m = "PUT";
  const c = await fetch(base + "/c", { method: m, body: "x" });
  console.log(await c.text());
  const d = await fetch(base + "/d", { headers: { "x-b": "  sp \t" }, signal: null, redirect: "follow" });
  console.log(await d.text());
  const init = { method: "DELETE", headers: { "x-b": "held" } };
  const e = await fetch(base + "/e", init);
  console.log(await e.text());
  const f = await fetch(new URL("/f?q=1", base), { method: "POST", body: "bé" });
  console.log(await f.text());
  const g = await fetch(base + "/g", {});
  console.log(await g.text());
}

async function main(): Promise<void> {
  const nowhere = "http://127.0.0.1:1/";
  await refused("GET body", fetch(nowhere, { body: "x" }));
  await refused("bad method", fetch(nowhere, { method: "a b" }));
  await refused("TRACE", fetch(nowhere, { method: "trace" }));
  await refused("bad header", fetch(nowhere, { headers: { "a b": "1" } }));
  await refused("bad value", fetch(nowhere, { headers: { "x-b": "a\nb" } }));
  await refused("wide value", fetch(nowhere, { headers: { "x-b": "Ā" } }));
  await refused("manual", fetch(nowhere, { redirect: "manual" }));
  if (process.platform === "linux") {
    console.log("request skipped");
  } else {
    await probe();
  }
}

main();
