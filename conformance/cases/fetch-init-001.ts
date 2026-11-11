// fetch with an init sends the method, the headers and the body asked
// for, and the Response it answers carries the status, reason phrase,
// headers, URL and body that came back. A local one-shot server
// (python3, bound to a free port before the program reads it, gone
// after four requests or 20 s in all) echoes each request's method,
// path, content type, X-A header and body, answers with 201 Made and
// three headers, and redirects /redir to /final. The init conversions
// that refuse a request reject before anything is sent. A host whose
// runtime has no HTTP client (linux) skips the requests. The expected
// output is node's: bun sends a string body with no content type,
// where the Fetch Standard (§5.4, Request constructor step 36) sets
// text/plain;charset=UTF-8.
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
  "    for _ in range(4):",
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
  "        if path == '/redir':",
  "            c.sendall(b'HTTP/1.1 302 Found\\r\\nLocation: /final\\r\\nContent-Length: 0\\r\\nConnection: close\\r\\n\\r\\n')",
  "            c.close()",
  "            c, _ = s.accept()",
  "            data = b''",
  "            while b'\\r\\n\\r\\n' not in data:",
  "                data += c.recv(65536)",
  "            method, path, _ = data.decode('latin-1').split('\\r\\n')[0].split(' ')",
  "        echo = '%s %s ct=%s xa=%s len=%d ' % (method, path, h.get('content-type', '-'), h.get('x-a', '-'), n)",
  "        out = echo.encode() + body",
  "        c.sendall(b'HTTP/1.1 201 Made\\r\\nX-Reply: yes\\r\\nSet-Cookie: a=1\\r\\nSet-Cookie: b=2\\r\\nContent-Length: ' + str(len(out)).encode() + b'\\r\\nConnection: close\\r\\n\\r\\n' + out)",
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

  const r = await fetch(base + "/a", { method: "POST", body: "héllo", headers: { "X-A": "one" } });
  console.log(r.status, r.ok, r.statusText, r.url === base + "/a", r.redirected);
  console.log(r.headers.get("x-reply"), r.headers.getSetCookie().join("|"));
  console.log(await r.text());

  const h = new Headers([["x-a", "two"], ["content-type", "application/json"]]);
  const p = await fetch(base + "/b", { method: "put", headers: h, body: JSON.stringify({ k: 1 }) });
  console.log(await p.text());

  const d = await fetch(base + "/c", { method: "DELETE" });
  console.log(await d.text());

  const g = await fetch(base + "/redir");
  console.log(g.url === base + "/final", g.redirected);
  console.log(await g.text());
}

async function main(): Promise<void> {
  const nowhere = "http://127.0.0.1:1/";
  await refused("GET body", fetch(nowhere, { body: "x" }));
  await refused("HEAD body", fetch(nowhere, { method: "HEAD", body: "x" }));
  await refused("bad method", fetch(nowhere, { method: "a b" }));
  await refused("TRACE", fetch(nowhere, { method: "trace" }));
  await refused("bad header", fetch(nowhere, { headers: { "a b": "1" } }));
  await refused("bad init", fetch(nowhere, 5 as any));
  if (process.platform === "linux") {
    console.log("request skipped");
  } else {
    await probe();
  }
}

main();
