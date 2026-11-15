import { createServer, connect } from "node:net";

// a port the system handed out and nobody listens on any more
const probe = createServer();
probe.listen(0, "127.0.0.1", () => {
  const port: number = probe.address().port;
  probe.close(() => {
    const client = connect(port, "127.0.0.1");
    client.on("connect", () => {
      console.log("unexpected connect");
    });
    client.on("error", (err: any) => {
      console.log("error code:", err.code);
      console.log("syscall:", err.syscall);
      console.log("address:", err.address);
      console.log("port matches:", err.port === port);
      console.log("message:", String(err.message).replace(String(port), "PORT"));
      console.log("errno negative:", err.errno < 0);
    });
    client.on("close", (hadError: boolean) => {
      console.log("close, had error:", hadError, "destroyed:", client.destroyed);
    });
  });
});
