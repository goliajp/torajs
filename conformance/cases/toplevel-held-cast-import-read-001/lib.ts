export interface Foo { v: number }

const n = process.argv.length > 100 ? 0 : 4
const src: Foo[] = []
for (let i = 0; i < n; i++) src.push({ v: i })
const raw: any = JSON.parse(JSON.stringify(src))[2]

export function one(x: Foo): number { return x.v * 10 }

export const p = raw as Foo
export const get = () => one(p)
export function h(): number { return p.v }
