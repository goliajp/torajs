// a class K exported under another name beside a class expression
// named K: the export face renames the class, not the expression's K
class K {
  v: number = 9;
}
const h = class K {
  static same(): boolean {
    return K === h;
  }
  static tag(): string {
    return typeof K + " " + (new K() instanceof h);
  }
};
export { K as L, h };
