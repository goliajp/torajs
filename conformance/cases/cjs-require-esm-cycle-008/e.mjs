console.log("e body");
function init(n) {
  console.log("init", n);
  return n * 2;
}
export const v = init(21);
export let w = init(1);
