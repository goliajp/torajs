function h(): number { return 1; }
function g() { for (let i = 0; i < 2; i++) { if (i === 1) return h(); var h = () => "s"; } }
console.log(g(), typeof g(), h());
