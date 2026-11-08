// The promise fetch answers takes then / catch / finally like any
// other. The address is one nothing listens on; whether the request
// rejects or fulfills with no response depends on the platform's
// client, so each chain prints only what both outcomes share, and the
// chains run one after another so the order of their output does not
// depend on which way they settled.

const url = "http://127.0.0.1:1/";

async function main(): Promise<void> {
  await fetch(url).then(
    (r) => console.log("then settled", r.status >= 0),
    (e) => console.log("then settled", e instanceof Error),
  );

  await fetch(url)
    .then((r) => r.status)
    .catch(() => -1)
    .then((n) => console.log("chain", typeof n));

  await fetch(url)
    .catch(() => undefined)
    .finally(() => console.log("finally ran"));
}

main();
