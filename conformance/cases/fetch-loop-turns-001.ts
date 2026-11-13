// The event loop turns while a fetch is in flight: a timer due during
// the request fires before the response arrives, and an interval keeps
// ticking until it does. A local one-shot server (python3, bound to a
// free port before the program reads it, gone after one connection or
// 20 s in all) reads the request and answers 300 ms later. A host whose
// runtime fetches only through a blocking client (linux) skips the
// request.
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
  "    c, _ = s.accept()",
  "    c.recv(65536)",
  "    time.sleep(0.3)",
  "    c.sendall(b'HTTP/1.1 200 OK\\r\\nContent-Length: 5\\r\\nConnection: close\\r\\n\\r\\nhello')",
  "    c.close()",
  "os._exit(0)",
].join("\n");

async function probe(): Promise<void> {
  const port = execFileSync("python3", ["-c", SERVER], { encoding: "utf8" }).trim();
  const events: string[] = [];
  let ticks = 0;
  setTimeout(() => events.push("timer"), 30);
  const iv = setInterval(() => {
    ticks++;
  }, 20);
  const r = await fetch("http://127.0.0.1:" + port + "/slow");
  events.push("response " + r.status);
  clearInterval(iv);
  console.log(events.join(", "));
  console.log("ticked while waiting", ticks >= 3);
  console.log(await r.text());
}

if (process.platform === "linux") {
  console.log("request skipped");
} else {
  probe();
}
