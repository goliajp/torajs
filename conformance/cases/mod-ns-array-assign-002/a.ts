// §10.4.6.8 — a namespace object reads an array export's binding on
// every access, after a destructuring, logical or for-of assignment
// stored a new array there
export let nums: number[] = [1];
[nums] = [[3, 4]];
export let words: string[] | undefined = undefined;
words ??= ["q", "r"];
export let fracs: number[] = [0.5];
for (fracs of [[1.5, 2]]) {
}
export let more: number[] = [1];
({ more } = { more: [7, 8] });
