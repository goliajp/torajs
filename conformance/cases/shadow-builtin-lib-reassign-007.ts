// A program's own function declaration spelled with a leading `__` is
// still a mutable binding of its scope (§9.1.1.1.5
// SetMutableBinding): writing it changes what the name reads
// afterwards.
function __f(): number {
  return 1;
}
console.log(__f());
(__f as any) = "x";
console.log(__f);
