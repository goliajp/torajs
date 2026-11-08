// §21.4.4.20-34 and annexB §B.2.3.2: a per-field Date setter reads
// [[DateValue]] before its arguments' ToNumber steps, so a valueOf
// that changes the receiver changes the stored value but not what the
// setter computes from.

// a valid date that valueOf invalidates: the setter still computes
// from the earlier time value
let dt = new Date(0);
const toNaN: any = {
  valueOf() {
    dt.setTime(NaN);
    return 1;
  },
};
let r = dt.setUTCHours(toNaN);
console.log("utc-hours", r, dt.getTime());
dt = new Date(0);
r = dt.setHours(toNaN);
console.log("hours", r === dt.getTime(), dt.getHours());
dt = new Date(0);
r = dt.setUTCMinutes(5, toNaN);
console.log("utc-minutes", r, dt.getUTCMinutes(), dt.getUTCSeconds());
dt = new Date(0);
r = dt.setMonth(toNaN);
console.log("month", r === dt.getTime(), dt.getMonth());
dt = new Date(0);
r = dt.setUTCMilliseconds(toNaN);
console.log("utc-ms", r);

// an invalid date that valueOf makes valid: the result is NaN and the
// stored value is what valueOf wrote
dt = new Date(NaN);
const toZero: any = {
  valueOf() {
    dt.setTime(0);
    return 1;
  },
};
r = dt.setDate(toZero);
console.log("date", r, dt.getTime());
dt = new Date(NaN);
r = dt.setUTCSeconds(toZero, 7);
console.log("utc-seconds", r, dt.getTime());

// the year family treats an invalid earlier value as +0
dt = new Date(5000);
const toNaN2: any = {
  valueOf() {
    dt.setTime(NaN);
    return 1971;
  },
};
dt.setTime(NaN);
r = dt.setUTCFullYear(toNaN2);
console.log("utc-full-year", r);

// every argument is evaluated before any ToNumber runs
const order: string[] = [];
const tag = (name: string): any => ({
  valueOf() {
    order.push("valueOf " + name);
    return 1;
  },
});
dt = new Date(0);
dt.setUTCHours(
  (order.push("arg h"), tag("h")),
  (order.push("arg m"), tag("m")),
  (order.push("arg s"), 2),
);
console.log(order.join(", "));

// a throwing valueOf leaves the date unchanged
dt = new Date(0);
try {
  dt.setUTCHours({ valueOf() { throw new Error("boom"); } } as any);
} catch (e) {
  console.log("threw", (e as Error).message, dt.getTime());
}

// the same through an any-typed receiver
let da: any = new Date(0);
const viaAny: any = {
  valueOf() {
    da.setTime(NaN);
    return 1;
  },
};
console.log("any-utc-hours", da.setUTCHours(viaAny), da.getTime());
da = new Date(NaN);
const viaAny2: any = {
  valueOf() {
    da.setTime(0);
    return 1;
  },
};
console.log("any-utc-date", da.setUTCDate(viaAny2), da.getTime());
console.log("any-plain", new Date(0).setUTCMinutes(3) as any);

// all-number arguments keep the direct entry
const plain = new Date(0);
console.log("plain", plain.setUTCHours(2, 30), plain.setUTCDate(3));
