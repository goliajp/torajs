function main(): void {
  const xs: number[] = [721, 722, 723, 724, 725, 726, 727, 728];
  let s = 0;
  for (let i = 0; i < xs.length; i++)
    s += i === 2 ? (xs.splice(1, 7), xs[i]) : xs[i];
  console.log("sum", s, "len", xs.length);
}
main();
