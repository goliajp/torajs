// A fetch in flight is aborted by its signal: the request is cancelled
// and the fetch rejects with the signal's reason (Fetch §5.1 fetch(),
// step 11), the default AbortError or the reason given; the program
// then ends at once, as nothing of the request is left to wait on. A
// local server (python3, bound to a free port before the program reads
// it, gone after 20 s) accepts every connection and never answers. A
// host whose runtime fetches only through a blocking client (linux)
// skips the requests.
import { execFileSync } from "node:child_process";

const SERVER = [
  "import os, signal, socket, sys, time",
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
  "    held = []",
  "    while True:",
  "        c, _ = s.accept()",
  "        held.append(c)",
  "os._exit(0)",
].join("\n");

async function probe(): Promise<void> {
  const port = execFileSync("python3", ["-c", SERVER], { encoding: "utf8" }).trim();
  const base = "http://127.0.0.1:" + port;
  const started = Date.now();

  const ac = new AbortController();
  setTimeout(() => ac.abort(), 20);
  try {
    const r = await fetch(base + "/hang", { signal: ac.signal });
    console.log("fulfilled", r.status);
  } catch (e: any) {
    console.log(e.name, e instanceof DOMException, e.message);
  }

  const why = new Error("why");
  const bc = new AbortController();
  setTimeout(() => bc.abort(why), 20);
  await fetch(base + "/hang", { method: "POST", body: "x", signal: bc.signal }).then(
    (r: any) => console.log("fulfilled", r.status),
    (e: any) => console.log("rejected with the reason itself", e === why),
  );

  // aborting again, or after the rejection, changes nothing
  ac.abort();
  console.log("quick", Date.now() - started < 5000);
}

if (process.platform === "linux") {
  console.log("request skipped");
} else {
  probe();
}
