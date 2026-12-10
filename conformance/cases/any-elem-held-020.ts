function r(v: any): Map<string, number> { return v }
const m = r(JSON.parse('{"z":1}'));
console.log("got");
console.log(m.size);
