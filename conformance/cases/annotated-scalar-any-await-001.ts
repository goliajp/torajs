// A `number` / `boolean` binding initialized with an `await` whose
// settled value is of unknown type binds that value: the annotation
// converts nothing, so a string under `number` stays a string.

async function main() {
  const p: Promise<any> = Promise.resolve("7")
  const n: number = await p
  console.log(typeof n, n + 1)
  const q: any = Promise.resolve("8")
  const m: number = await q
  console.log(typeof m, m + 1)
  const r: Promise<any> = Promise.resolve(0)
  const b: boolean = await r
  console.log(typeof b, b)
  const t: Promise<any> = Promise.resolve(41)
  const k: number = await t
  console.log(typeof k, k + 1)
}
main()
