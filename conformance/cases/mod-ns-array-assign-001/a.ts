// §10.4.6.8 — a namespace object reads an array export's binding on
// every access, after the module assigned it a new array too
export let nums: number[] = [1];
nums = [3, 4];
export let words: string[] = ["p"];
words = ["q", "r"];
export let fracs: number[] = [0.5];
fracs = [1.5, 2];
