// a class expression named K beside the module's class K, which the
// importer renames: inside the expression K is still the expression
export class K {
  v: number = 7;
}
export const h = class K {
  static same(): boolean {
    return K === h;
  }
  static make(): object {
    return new K();
  }
};
export const plain = class K {
  m(): number {
    return 1;
  }
};
