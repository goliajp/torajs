// A fetch with a signal reads a body that has no length and is not
// chunked, so it ends when the server closes the connection. A local
// one-shot server (python3, bound to a free port before the program
// reads it, gone after two connections or 20 s in all) answers the
// first request with the head, the body and the close at once, and the
// second with the head and part of the body, the rest 300 ms later and
// then the close: that fetch fulfils on the head, a timer fires while
// the body is still arriving, and the body reads whole once the
// connection ends. A host whose runtime fetches only through a
// blocking client (linux) skips the requests.
import { execFileSync } from "node:child_process";

const SERVER = [
  "import os, signal, socket, sys, time",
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
  "    head = b'HTTP/1.1 200 OK\\r\\nContent-Type: text/plain\\r\\nConnection: close\\r\\n\\r\\n'",
  "    c, _ = s.accept()",
  "    c.recv(65536)",
  "    c.sendall(head + b'all at once')",
  "    c.close()",
  "    c, _ = s.accept()",
  "    c.recv(65536)",
  "    c.sendall(head + b'first part, ')",
  "    time.sleep(0.3)",
  "    c.sendall(b'second part')",
  "    c.close()",
  "os._exit(0)",
].join("\n");

async function probe(): Promise<void> {
  const port = execFileSync("python3", ["-c", SERVER], { encoding: "utf8" }).trim();
  const base = "http://127.0.0.1:" + port;

  const ac = new AbortController();
  const r = await fetch(base + "/once", { signal: ac.signal });
  console.log("fulfilled", r.status, r.headers.get("content-length"));
  console.log("text", await r.text());

  const events: string[] = [];
  const bc = new AbortController();
  const s = await fetch(base + "/parts", { signal: bc.signal });
  events.push("fulfilled " + s.status);
  setTimeout(() => events.push("timer"), 30);
  const t = await s.text();
  events.push("text " + t);
  console.log(events.join("\n"));
  // aborting once the body is whole changes nothing
  bc.abort();
  ac.abort();
  console.log("used", r.bodyUsed, s.bodyUsed);
}

if (process.platform === "linux") {
  console.log("request skipped");
} else {
  probe();
}
