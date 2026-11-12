// A program that calls fetch with a string input alone and reads each
// response only through its attributes and text() answers through the
// native response cell; fetch-native-002 runs the same code through the
// injected Response class, with the same output. The attributes, the
// body read once (bodyUsed flips, a second text() rejects with a
// TypeError), a null body status whose body is never marked used, and
// the same reads through a handler's any parameter. A local one-shot
// server (python3, bound to a free port before the program reads it,
// gone after three requests or 20 s in all) answers /none with 204 and
// anything else with 200 OK and "hello". A host whose runtime has no
// HTTP client (linux) skips the requests.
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
  "        if req.startswith(b'GET /none '):",
  "            c.sendall(b'HTTP/1.1 204 No Content\\r\\nConnection: close\\r\\n\\r\\n')",
  "        else:",
  "            c.sendall(b'HTTP/1.1 200 OK\\r\\nContent-Length: 5\\r\\nConnection: close\\r\\n\\r\\nhello')",
  "        c.close()",
  "os._exit(0)",
].join("\n");

async function probe(): Promise<void> {
  const port = execFileSync("python3", ["-c", SERVER], { encoding: "utf8" }).trim();
  const url = "http://127.0.0.1:" + port + "/";

  const r = await fetch(url);
  console.log(r.status, r.ok, r.statusText, r.url === url, r.redirected, r.type);
  console.log(r.bodyUsed, await r.text(), r.bodyUsed);
  await r.text().then(
    (t) => console.log("read twice", t),
    (e) => console.log("read twice", e.name, e.message),
  );

  const none = await fetch(url + "none");
  console.log(none.status, none.ok, none.statusText);
  console.log(JSON.stringify(await none.text()), none.bodyUsed);

  await fetch(url).then(async (x: any) => {
    console.log(x.status, x.ok, x.statusText, x.url === url, x.redirected, x.type, x.bodyUsed);
    console.log(await x.text(), x.bodyUsed);
    await x.text().catch((e: any) => console.log("any read twice", e.name));
  });
}

if (process.platform === "linux") {
  console.log("request skipped");
} else {
  probe();
}
