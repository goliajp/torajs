class AbortSignal { tag(): string { return "user"; } }
const __AbortSignal: number = 7;
console.log(new AbortSignal().tag(), __AbortSignal);
