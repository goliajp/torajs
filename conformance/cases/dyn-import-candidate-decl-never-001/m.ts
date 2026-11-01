function boom(): never {
  throw new RangeError("boom");
}
export const v: number = boom();
