// A request nothing answers gets no response, which is a network
// error: fetch's promise rejects with a TypeError, through await and
// through then's rejection handler alike. The address is one nothing
// listens on, so the case needs no network. The message names the
// failure; a host whose runtime has no HTTP client says that instead.

const url = "http://127.0.0.1:1/";

async function main(): Promise<void> {
  try {
    const r = await fetch(url);
    console.log("fulfilled", r.status);
  } catch (e) {
    console.log(e.name, e instanceof TypeError);
    console.log(e.message);
  }

  await fetch(url).then(
    (r) => console.log("then fulfilled", r.status),
    (e) => console.log("then rejected", e.name),
  );

  const status = await fetch(url)
    .then((r) => r.status)
    .catch(() => -1);
  console.log("status", status);
}

main();
