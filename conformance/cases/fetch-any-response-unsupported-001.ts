// The Response members not modelled yet (ok, statusText, url, headers,
// json and the rest) must not read as undefined through an any slot:
// each throws a TypeError saying it is not supported. bun answers the
// real values, so the expected output is written by hand from that
// rule; status and text() still answer as bun does. A local one-shot
// server (python3, gone after one request or 20 s in all) answers
// "hello". A host whose runtime has no HTTP client (linux) skips the
// request.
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
  "    c, _ = s.accept()",
  "    c.recv(65536)",
  "    c.sendall(b'HTTP/1.1 200 OK\\r\\nContent-Length: 5\\r\\nConnection: close\\r\\n\\r\\nhello')",
  "    c.close()",
  "os._exit(0)",
].join("\n");

function attempt(label: string, f: () => any): void {
  try {
    console.log(label, f());
  } catch (e: any) {
    console.log(label, e.name, e.message);
  }
}

async function probe(): Promise<void> {
  const port = execFileSync("python3", ["-c", SERVER], { encoding: "utf8" }).trim();
  const r: any = await fetch("http://127.0.0.1:" + port + "/");
  console.log(r.status);
  attempt("ok", () => r.ok);
  attempt("statusText", () => r.statusText);
  attempt("headers", () => typeof r.headers);
  attempt("json", () => typeof r.json);
  console.log(await r.text());
}

if (process.platform === "linux") {
  console.log("request skipped");
} else {
  probe();
}
