export class S { static s(x: bigint): string { return typeof x } }
export default class Dflt { static s(x: bigint): string { return typeof x } }
export class N { static s(x: number): string { return typeof x + ":" + String(x) } }
