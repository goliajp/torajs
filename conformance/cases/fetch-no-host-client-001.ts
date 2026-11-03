// fetch on a host whose runtime provides no HTTP client (linux) rejects
// with a TypeError instead of failing to link or crashing. The request
// never leaves the process there, so the case needs no network; other
// platforms skip the request, since their answer depends on the network.

async function probe(): Promise<void> {
  try {
    const r = await fetch("http://127.0.0.1:9/");
    console.log("fulfilled", r.status);
  } catch (e) {
    console.log(e instanceof TypeError);
    console.log(e.message);
  }
}

if (process.platform === "linux") {
  probe();
} else {
  console.log("request skipped");
}
