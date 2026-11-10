// a class generator method and an async generator collect their rest once
class K { *m(...xs: number[]) { yield xs.length; yield typeof xs[0] } }
for (const v of new K().m(3)) console.log("cls direct", v)
for (const v of new K().m(3, 4, 5)) console.log("cls direct", v)
class A { *m(...xs: any[]) { yield xs.length } }
{ const a: any = new A(); for (const v of a.m(5, 6)) console.log("cls any", v) }
for (const v of new A().m(1, 2, 3)) console.log("cls any direct", v)
async function* g(...xs: number[]) { yield xs.length; yield typeof xs[0] }
async function main() {
  { const h: any = g; for await (const v of h("s")) console.log("async", v) }
  { const h: any = g; for await (const v of h(1, 2, 3)) console.log("async", v) }
  for await (const v of g(5)) console.log("async direct", v)
}
main()
