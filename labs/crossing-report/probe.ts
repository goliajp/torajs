// A field typed `any` admitted where an object type is expected: the
// checker must note both field-name sequences, so a report with no
// struct line means the switch or the report is broken.
function mkh(): { b: any } {
  return { b: JSON.parse("1") };
}
const q: { b: { k: number } } = mkh();
console.log(typeof q.b);
