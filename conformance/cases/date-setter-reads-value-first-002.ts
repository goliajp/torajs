// the read-before order for annexB setYear, for an object argument
// typed as a number, and for a throwing argument: the conversions
// after it never run and the date keeps its value

let dt = new Date(0);
const bump: any = {
  valueOf() {
    dt.setTime(NaN);
    return 99;
  },
};
const r1 = (dt as any).setYear(bump);
console.log("set-year", r1, dt.getTime());

class Box {
  constructor(private v: number) {}
  valueOf() {
    dt.setTime(NaN);
    return this.v;
  }
}
dt = new Date(0);
const r2 = dt.setUTCHours(new Box(3) as unknown as number);
console.log("object-arg", r2, dt.getUTCHours());

const seen: string[] = [];
const boom = {
  valueOf(): number {
    seen.push("boom");
    throw new RangeError("stop");
  },
};
const late = {
  valueOf(): number {
    seen.push("late");
    return 1;
  },
};
dt = new Date(1000);
try {
  dt.setUTCHours(1, boom as unknown as number, late as unknown as number);
} catch (e) {
  console.log("threw", (e as Error).name, dt.getTime(), seen.join(","));
}
