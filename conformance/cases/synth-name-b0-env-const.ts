const __env = "user";
function mk(n: number): () => number { return () => n; }
function mk2(n: number): () => string { const __env = "e"; return () => __env + n; }
console.log(__env, mk(3)(), mk2(7)());
