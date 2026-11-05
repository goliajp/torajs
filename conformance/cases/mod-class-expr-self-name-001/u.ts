// the same with a module-level let K: the class expression's body
// reads the class, the rest of the module reads the let
let K = 5;
const g = class K {
  static same(): boolean {
    return K === g;
  }
};
K = K + 1;
export function report2(): string {
  return "let " + g.same() + " " + K;
}
