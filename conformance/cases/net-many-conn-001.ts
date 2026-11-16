// 100 loopback connections held open at once, opened 25 at a time, then
// all ended; a second round in the same process reuses the descriptors
import { createServer, connect, Server, Socket } from "node:net";

const N = 100;
const BATCH = 25;

class Round {
  name: string;
  after: () => void;
  accepted: Socket[] = [];
  opened: Socket[] = [];
  up: number = 0;
  closed: number = 0;
  started: number = 0;
  port: number = 0;
  server: Server;

  constructor(name: string, after: () => void) {
    this.name = name;
    this.after = after;
    this.server = createServer();
    this.server.on("connection", (s: Socket) => {
      this.accepted.push(s);
      s.on("close", () => {
        this.closed++;
        if (this.closed === N) {
          this.server.close();
          console.log(this.name, "closed", this.closed);
          this.after();
        }
      });
      this.next();
    });
    this.server.listen(0, "127.0.0.1", () => {
      this.port = this.server.address().port;
      this.next();
    });
  }

  next(): void {
    if (this.up < this.started || this.accepted.length < this.started) return;
    if (this.started === N) {
      console.log(this.name, this.up, this.accepted.length);
      for (const s of this.opened) s.end();
      return;
    }
    const end = Math.min(N, this.started + BATCH);
    for (let k = this.started; k < end; k++) {
      const c = connect(this.port, "127.0.0.1");
      c.on("connect", () => {
        this.up++;
        this.next();
      });
      c.on("error", (err: any) => {
        console.log("connection", k, "failed:", err.code);
        process.exit(1);
      });
      this.opened.push(c);
    }
    this.started = end;
  }
}

new Round("first", () => {
  new Round("second", () => {});
});
