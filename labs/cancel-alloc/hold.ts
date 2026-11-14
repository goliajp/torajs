// The peer of fetch.ts, run as its own process (bun run hold.ts PORT) so
// that its allocations stay out of the probe's count: "/head" never
// answers; "/half" sends a head announcing 10 bytes and 5 of them.
import http from "node:http";

const port = Number(process.argv[2]);
const held: any[] = [];
http
  .createServer((req: any, res: any) => {
    held.push(res);
    if (req.url === "/half") {
      res.writeHead(200, { "Content-Type": "text/plain", "Content-Length": "10" });
      res.write("hello");
    }
  })
  .listen(port, "127.0.0.1", () => console.log("holding", port));
