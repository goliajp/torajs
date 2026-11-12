// A program whose every fetch takes the input alone, and that reads the
// response only through members it names, gets the same answers from
// them as any other: status, ok, statusText, url, redirected, type, the
// headers (get, has, getSetCookie, set, delete), text() read once,
// bodyUsed, and the response's string tag. A local one-shot server
// (python3, bound to a free port before the program reads it, gone
// after two requests or 20 s in all) answers each request with 200 OK,
// two cookies, a header and "hello". A host whose runtime has no HTTP
// client (linux) skips the requests.
import { execFileSync } from "node:child_process";

const SERVER = [
  "import os, signal, socket, sys",
  "s = socket.socket()",
  "s.bind(('127.0.0.1', 0))",
  "s.listen(4)",
  "print(s.getsockname()[1])",
  "sys.stdout.flush()",
  "if os.fork() == 0:",
  "    os.setsid()",
  "    fd = os.open(os.devnull, os.O_RDWR)",
  "    for n in (0, 1, 2):",
  "        os.dup2(fd, n)",
  "    signal.alarm(20)",
  "    for _ in range(2):",
  "        c, _ = s.accept()",
  "        c.recv(65536)",
  "        c.sendall(b'HTTP/1.1 200 OK\\r\\nX-Reply: yes\\r\\nSet-Cookie: a=1\\r\\nSet-Cookie: b=2\\r\\nContent-Length: 5\\r\\nConnection: close\\r\\n\\r\\nhello')",
  "        c.close()",
  "os._exit(0)",
].join("\n");

async function probe(): Promise<void> {
  const port = execFileSync("python3", ["-c", SERVER], { encoding: "utf8" }).trim();
  const url = "http://127.0.0.1:" + port + "/";

  const r = await fetch(url);
  console.log(r.status, r.ok, r.statusText, r.url === url, r.redirected, r.type);
  const h = r.headers;
  console.log(h.get("x-reply"), h.has("X-Reply"), h.has("x-none"), h.getSetCookie().length);
  h.set("x-reply", "no");
  h.delete("content-length");
  console.log(h.get("x-reply"), h.has("content-length"), h.get("x-none"));
  console.log(r.bodyUsed, await r.text(), r.bodyUsed);
  await r.text().then(
    (t) => console.log("read twice", t),
    (e) => console.log("read twice", e.name),
  );
  console.log(`${r}`, String(r.headers));

  const n = await fetch(url).then((x) => x.status);
  console.log("then", n);
}

if (process.platform === "linux") {
  console.log("request skipped");
} else {
  probe();
}
