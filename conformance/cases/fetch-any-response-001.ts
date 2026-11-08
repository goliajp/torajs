// A Response held in an any slot answers its members the way a typed
// one does: status is a number, text() a promise of the body, both read
// and called through the any lane. A local one-shot server (python3,
// bound to a free port before the program reads it, gone after three
// requests or 20 s in all) answers each request with "hello". A host whose
// runtime has no HTTP client (linux) skips the requests.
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
  "    for _ in range(3):",
  "        c, _ = s.accept()",
  "        c.recv(65536)",
  "        c.sendall(b'HTTP/1.1 200 OK\\r\\nContent-Length: 5\\r\\nConnection: close\\r\\n\\r\\nhello')",
  "        c.close()",
  "os._exit(0)",
].join("\n");

async function probe(): Promise<void> {
  const port = execFileSync("python3", ["-c", SERVER], { encoding: "utf8" }).trim();
  const url = "http://127.0.0.1:" + port + "/";

  const r: any = await fetch(url);
  console.log(typeof r.status, r.status, r.status === 200);
  const body = await r.text();
  console.log(typeof body, body);

  const p = fetch(url);
  const n = await p.then((x) => x.status);
  console.log("then", n);

  const q: any = fetch(url);
  const t = await q.then((x: any) => x.text());
  console.log("any then", t);
}

if (process.platform === "linux") {
  console.log("request skipped");
} else {
  probe();
}
