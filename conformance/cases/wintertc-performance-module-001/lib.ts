const performance = {
  now(): number {
    return -5;
  },
};
export function libNow(): number {
  return performance.now();
}
