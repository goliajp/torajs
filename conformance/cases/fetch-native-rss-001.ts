// A native response cell read through a handler's parameter
// (`.then((r) => r.status)`), through a closure that captures that
// parameter, or at once off the await (`(await fetch(u)).status`) is
// released once the read is done: RSS over 2000 more fetches of a 10 kB
// body stays within 12 MB for each shape (a cell kept alive holds its
// body, about 13 kB a fetch). The program reads each response only
// through its attributes, so it takes the native cell. A local server (python3, bound to a free port before the
// program reads it, gone after its requests or 60 s in all) answers
// every request with 200 and the body. A host whose runtime has no
// HTTP client (linux) skips the requests.
import { execFileSync } from "node:child_process";

const WARM = 1000;
const ROUND = 2000;
const LIMIT_KB = 12288;
const SERVER = [
  "import os, signal, socket, sys",
  "s = socket.socket()",
  "s.bind(('127.0.0.1', 0))",
  "s.listen(16)",
  "print(s.getsockname()[1])",
  "sys.stdout.flush()",
  "if os.fork() == 0:",
  "    os.setsid()",
  "    fd = os.open(os.devnull, os.O_RDWR)",
  "    for n in (0, 1, 2):",
  "        os.dup2(fd, n)",
  "    signal.alarm(60)",
  "    body = b'x' * 10240",
  "    head = b'HTTP/1.1 200 OK\\r\\nContent-Length: 10240\\r\\nConnection: close\\r\\n\\r\\n'",
  "    for _ in range(" + (WARM + 3 * ROUND) + "):",
  "        c, _ = s.accept()",
  "        c.recv(65536)",
  "        c.sendall(head + body)",
  "        c.close()",
  "os._exit(0)",
].join("\n");

function rssKb(): number {
  const out = execFileSync("ps", ["-o", "rss=", "-p", String(process.pid)], { encoding: "utf8" });
  return parseInt(out.trim(), 10);
}

async function probe(): Promise<void> {
  const port = execFileSync("python3", ["-c", SERVER], { encoding: "utf8" }).trim();
  const url = "http://127.0.0.1:" + port + "/";

  let sum = 0;
  for (let i = 0; i < WARM; i++) {
    sum += await fetch(url).then((r) => r.status);
  }

  let before = rssKb();
  for (let i = 0; i < ROUND; i++) {
    sum += await fetch(url).then((r) => r.status);
  }
  console.log("then parameter", rssKb() - before < LIMIT_KB);

  before = rssKb();
  for (let i = 0; i < ROUND; i++) {
    sum += await fetch(url).then((r) => {
      const read = () => r.status;
      return read();
    });
  }
  console.log("closure capture", rssKb() - before < LIMIT_KB);

  before = rssKb();
  for (let i = 0; i < ROUND; i++) {
    sum += (await fetch(url)).status;
  }
  console.log("awaited member", rssKb() - before < LIMIT_KB);

  console.log(sum === 200 * (WARM + 3 * ROUND));
}

if (process.platform === "linux") {
  console.log("request skipped");
} else {
  probe();
}
