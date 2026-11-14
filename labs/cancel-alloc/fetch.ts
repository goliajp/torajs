// Allocation probe for aborting a fetch, run by run.sh under a census tr
// against hold.ts in another process.
// argv: mode n port path
//   path "/head": the peer never answers, the abort cancels a request in flight
//   path "/half": the peer sends the head and half the body, the abort
//                 cancels the body while text() waits on it
//   x:   n fetches in flight, each with its own controller, then exit
//   a:   the same, then each aborted and its rejection seen, then exit
//   seq: n times fetch, abort at once, see the rejection
// (count(a) - count(x)) / n is what one abort allocates, the rejection
// reaching the program's handler included. Every abort passes one reason
// made up front: the default reason is a new AbortError each time, as the
// DOM Standard asks.
const mode = process.argv[2];
const n = Number(process.argv[3]);
const url = "http://127.0.0.1:" + process.argv[4] + process.argv[5];
const half = process.argv[5] === "/half";
const why = new Error("why");

let seen = 0;
let wake = (): void => {};
const see = (e: any): void => {
  seen++;
  if (seen === n) {
    wake();
  }
};
const all = (): Promise<void> =>
  new Promise<void>((resolve: () => void): void => {
    wake = resolve;
    if (seen === n) {
      resolve();
    }
  });
const sleep = (ms: number): Promise<void> =>
  new Promise<void>((resolve: () => void): void => {
    setTimeout(resolve, ms);
  });

async function warm(): Promise<void> {
  for (let i = 0; i < 8; i++) {
    const ac = new AbortController();
    const p = fetch(url, { signal: ac.signal });
    ac.abort(why);
    await p.then(
      (r: any) => {},
      (e: any) => {},
    );
  }
}

async function main(): Promise<void> {
  await warm();
  if (mode === "seq") {
    for (let i = 0; i < n; i++) {
      const ac = new AbortController();
      const p = fetch(url, { signal: ac.signal });
      ac.abort(why);
      await p.then(
        (r: any) => {},
        (e: any) => {},
      );
    }
    process.exit(0);
  }
  const acs: AbortController[] = [];
  for (let i = 0; i < n; i++) {
    acs.push(new AbortController());
  }
  if (half) {
    let heads = 0;
    let headsIn = (): void => {};
    const headsAll = new Promise<void>((resolve: () => void): void => {
      headsIn = resolve;
    });
    for (let i = 0; i < n; i++) {
      fetch(url, { signal: acs[i].signal }).then((r: any) => {
        r.text().then((t: string) => {}, see);
        heads++;
        if (heads === n) {
          headsIn();
        }
      });
    }
    await headsAll;
  } else {
    for (let i = 0; i < n; i++) {
      fetch(url, { signal: acs[i].signal }).then((r: any) => {}, see);
    }
    await sleep(300);
  }
  if (mode === "a") {
    for (let i = 0; i < n; i++) {
      acs[i].abort(why);
    }
    await all();
  }
  process.exit(0);
}

main();
