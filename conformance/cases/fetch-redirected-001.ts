// A response's redirected says whether a redirect was followed, not
// whether its URL is spelled as the input was: a URL with no path comes
// back with one ("/") and is not redirected, a 302 that was followed
// is. Both requests answer through the native response cell (each
// response read only through its attributes); fetch-redirected-002 runs
// them through the injected Response class. A local one-shot server
// (python3, bound to a free port before the program reads it, gone
// after three connections or 20 s in all) answers /r302 with a 302 to
// / and anything else with 200 OK. A host whose runtime has no HTTP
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
  "    for _ in range(3):",
  "        c, _ = s.accept()",
  "        req = c.recv(65536)",
  "        if req.startswith(b'GET /r302 '):",
  "            c.sendall(b'HTTP/1.1 302 Found\\r\\nLocation: /\\r\\nContent-Length: 0\\r\\nConnection: close\\r\\n\\r\\n')",
  "        else:",
  "            c.sendall(b'HTTP/1.1 200 OK\\r\\nContent-Length: 5\\r\\nConnection: close\\r\\n\\r\\nhello')",
  "        c.close()",
  "os._exit(0)",
].join("\n");

async function probe(): Promise<void> {
  const port = execFileSync("python3", ["-c", SERVER], { encoding: "utf8" }).trim();
  const base = "http://127.0.0.1:" + port;

  const plain = await fetch(base);
  console.log(plain.status, plain.redirected, plain.url === base + "/");

  const moved = await fetch(base + "/r302");
  console.log(moved.status, moved.redirected, moved.url === base + "/");
}

if (process.platform === "linux") {
  console.log("request skipped");
} else {
  probe();
}
