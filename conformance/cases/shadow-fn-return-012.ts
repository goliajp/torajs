function K(x: number): number { return x + 1; }
function b() { function K(s: string) { return s + "!"; } const g = () => K("ab"); return g(); }
console.log(b(), typeof b(), K(1));
