// Reserved words name members of an object type (IdentifierName,
// §13.2.5), with and without `readonly`, in a type literal and an
// interface; a legal program must not be refused at parse time.
function kind(e: { readonly type: string }): string {
  return e.type;
}
console.log(kind(new Event("ping")));
type Opts = { default: number; new: boolean; readonly class?: string };
const o: Opts = { default: 3, new: true };
console.log(o.default, o.new, o.class);
interface Step {
  readonly import: string;
  delete(n: number): number;
}
const s: Step = { import: "x", delete: (n: number) => n - 1 };
console.log(s.import, s.delete(5));
