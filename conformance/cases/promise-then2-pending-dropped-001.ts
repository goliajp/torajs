function never(): Promise<number> { return new Promise<number>(() => {}) }
let made = 0
for (let i = 0; i < 300; i++) {
  never().then((v: number) => v + 1, (e: any) => -1)
  never().finally(() => {})
  const o: any = { i }
  o.p = never().then(() => o, () => o)
  if (o.p !== undefined) made++
}
console.log(made)
const log: string[] = []
let go = (v: number) => {}
const src = new Promise<number>((res) => { go = res })
src.then((v: number) => { log.push("a" + v); return v }, () => 0)
src.finally(() => { log.push("f") })
src.then((v: number) => { log.push("b" + v); return v })
go(7)
await src; await null; await null
console.log(log.join(","))
const r = await Promise.reject(new Error("x")).then(() => 1, (e: any) => (e as Error).message.length)
console.log(r)
