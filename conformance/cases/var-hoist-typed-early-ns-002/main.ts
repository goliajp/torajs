console.log("main head");
import("./a.ts").then((m: any) => {
  console.log("main", m.n, m.flag, JSON.stringify(Object.values(m).map((v: any) => typeof v)));
});
