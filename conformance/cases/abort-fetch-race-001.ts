// Fetches whose responses all come in at once, aborted by the handler
// of the first one to settle: each of the others either settled before
// the abort or rejects with the reason (Fetch §5.1 fetch(), step 11),
// never both, and the program ends. The program spins past the
// server's answers without returning to the event loop, so the
// responses are already waiting when the aborts run. A local server
// (python3, bound to a free port before the program reads it, gone
// after 20 s) answers every request at once. A host whose runtime
// fetches only through a blocking client (linux) skips the requests.
import { execFileSync } from "node:child_process";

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
  "    signal.alarm(20)",
  "    held = []",
  "    while True:",
  "        c, _ = s.accept()",
  "        c.recv(65536)",
  "        c.sendall(b'HTTP/1.1 200 OK\\r\\nContent-Length: 2\\r\\n\\r\\nok')",
  "        held.append(c)",
  "os._exit(0)",
].join("\n");

const K = 4;

async function probe(): Promise<void> {
  const port = execFileSync("python3", ["-c", SERVER], { encoding: "utf8" }).trim();
  const base = "http://127.0.0.1:" + port;
  const why = new Error("why");
  const acs: AbortController[] = [];
  for (let i = 0; i < K; i++) {
    acs.push(new AbortController());
  }
  let first = true;
  const abortAll = (): void => {
    if (first) {
      first = false;
      for (let i = 0; i < K; i++) {
        acs[i].abort(why);
      }
    }
  };
  const all: Promise<string>[] = [];
  for (let i = 0; i < K; i++) {
    all.push(
      fetch(base + "/" + i, { signal: acs[i].signal }).then(
        (r: any): string => {
          abortAll();
          return r.status === 200 ? "ok" : "status " + r.status;
        },
        (e: any): string => {
          abortAll();
          return e === why ? "ok" : "rejected with " + e;
        },
      ),
    );
  }
  const until = Date.now() + 300;
  while (Date.now() < until) {}
  const got = await Promise.all(all);
  console.log("settled", got.length, "each fulfilled or rejected with the reason", got.every((s: string) => s === "ok"));
}

if (process.platform === "linux") {
  console.log("request skipped");
} else {
  probe();
}
