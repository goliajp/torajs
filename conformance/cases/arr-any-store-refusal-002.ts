// the only lock in the program is seal reached through a computed key
// whose literal type names it: the element store past the end still
// refuses, and an existing element still takes the write
const k = ("se" + "al") as "seal";
const sealed: any[] = [1, 2];
(Object as any)[k](sealed);
try {
  sealed[5] = 9;
  console.log("no throw", sealed.length);
} catch (e) {
  console.log((e as Error).constructor.name, sealed.length);
}
sealed[0] = "x";
console.log(sealed.join(","));
