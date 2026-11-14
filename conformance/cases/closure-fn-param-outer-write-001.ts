// A closure called through `any` (a promise executor, or a value read
// as `any`) that stores its own fn-typed parameter into an outer
// fn-typed binding still runs with the arguments it is handed: the
// resolving functions are callable, and the stored one settles.

function v1(): Promise<string> {
  const body = Promise.resolve("v1");
  return new Promise<string>((resolve: (r: string) => void, reject: (e: any) => void): void => {
    let fail = (e: any): void => {};
    const step = (): void => {
      fail("x");
    };
    Promise.resolve(1).then((n: number): void => {
      const b = new Promise<string>((ok: (t: string) => void, no: (e: any) => void): void => {
        fail = no;
        body.then((t: string): void => {
          try {
            ok(t);
            console.log("v1 ok returned");
          } catch (e) {
            console.log("v1 ok threw", String(e));
          }
        });
      });
      b.then((t: string): void => console.log("v1 b", t));
      resolve("r");
    });
  });
}

function v2(): Promise<string> {
  const body = Promise.resolve("v2");
  return new Promise<string>((resolve: (r: string) => void, reject: (e: any) => void): void => {
    Promise.resolve(1).then((n: number): void => {
      const b = new Promise<string>((ok: (t: string) => void, no: (e: any) => void): void => {
        body.then((t: string): void => {
          try {
            ok(t);
            console.log("v2 ok returned");
          } catch (e) {
            console.log("v2 ok threw", String(e));
          }
        });
      });
      b.then((t: string): void => console.log("v2 b", t));
      resolve("r");
    });
  });
}

function v3(): Promise<string> {
  const body = Promise.resolve("v3");
  let fail = (e: any): void => {};
  const b = new Promise<string>((ok: (t: string) => void, no: (e: any) => void): void => {
    fail = no;
    body.then((t: string): void => {
      try {
        ok(t);
        console.log("v3 ok returned");
      } catch (e) {
        console.log("v3 ok threw", String(e));
      }
    });
  });
  b.then((t: string): void => console.log("v3 b", t));
  return b;
}

// no promise constructor: the closure is called through `any`
function g(e: any): void {}

function v5(): void {
  const r2 = Promise.withResolvers<string>();
  r2.promise.then((t: string): void => console.log("v5 settled", t));
  let keep = g;
  const ex = (ok: (t: string) => void, no: (e: any) => void): void => {
    keep = no;
    ok("y");
  };
  try {
    (ex as any)(r2.resolve, r2.reject);
    console.log("v5 returned");
  } catch (e) {
    console.log("v5 threw", String(e));
  }
}

// the stored resolving function rejects its promise
function v6(): void {
  let fail = (e: any): void => {};
  const p = new Promise<string>((ok: (t: string) => void, no: (e: any) => void): void => {
    fail = no;
  });
  p.then(
    (t: string): void => console.log("v6 resolved", t),
    (e: any): void => console.log("v6 rejected", String(e)),
  );
  fail("boom");
}

v1();
v2();
v3();
v5();
v6();
