// A binding the program makes named fetch is not the host's: a
// parameter and a local of that name are called as themselves, and
// nothing is requested.

function run(fetch: (u: string) => Promise<string>): Promise<string> {
  return fetch("x");
}

function inner(): void {
  const fetch = (u: string): string => "local " + u;
  console.log(fetch("y"));
}

run((u) => Promise.resolve("param " + u)).then((s) => console.log(s));
inner();
