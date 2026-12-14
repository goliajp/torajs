// an address no interface of the machine holds cannot be listened on, and the error names that under its own code
import net from "node:net";
const srv = net.createServer();
srv.on("error", (e: any) => {
  console.log("listen error", e.code, e.syscall, typeof e.errno, e instanceof Error);
});
srv.listen(0, "192.0.2.1", () => {
  console.log("listening");
  srv.close();
});
