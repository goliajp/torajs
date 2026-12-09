// A handler on a promise that settles with nothing may end in a call
// that returns an object, and nothing reads the derived promise.
class Server {
  open = true;
  close(): Server {
    this.open = false;
    console.log("closed");
    return this;
  }
}
const server = new Server();
async function probe(): Promise<void> {
  console.log("probed");
}
probe().then(() => server.close());
