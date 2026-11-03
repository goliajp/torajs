# torajs-arr performance budgets

Hot path. Per-op budgets per the bench corpus.

| Path | Hot | Per-op (observed) |
| --- | --- | ---: |
| `arr.push` | **Yes** | ~5-10 ns (IR alwaysinline) |
| `arr.shift` (deque) | **Yes** | ~3-5 ns (head++ + len--) |
| `arr.push_unchecked` | **Yes** | ~3 ns (5-instr IR) |
| `arr[i]` index | **Yes** | ~1-3 ns (load only) |
| `arr.map` per element | Hot | ~10 ns + closure cost |
| `arr.filter` per element | Hot | ~10 ns + closure cost |
| `arr.slice` | Warm | ~50-100 ns + memcpy |
| `arr.sort` | Cold (per call) | O(n log n) |

## What's NOT budgeted

- **Sort algorithm** is delegated to `core::sort_unstable` for
  comparable elements; comparator-driven sorts use a hand-written
  quicksort. Sort latency depends on input distribution.
- **Array<Any> tag-aware ops**: each slot is 16 bytes (tag + value);
  ~2× the per-slot cost of Array<T>. Bench corpus dominated by
  Array<T>.
