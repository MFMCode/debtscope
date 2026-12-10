// expect: total=4 functions=1 quiet=4
// rules: no_count
async function quiet(x: number | null, items: number[], r: Promise<number>, n: number): Promise<number> {
  const a = x ?? 0;                   // no suma
  const b = items?.length;            // no suma
  const c = await r;                  // no suma
  let d = n; d ||= 1; d &&= 2; d ??= 3;   // no suman
  try {                               // no suma
    switch (n) {                      // +1
      case 1: break;                  // no suma
      default: break;
    }
  } finally {                         // no suma
  }
  while (d > 0) {                     // +1
    if (d === 1) { continue; }        // +2
    break;
  }
  return a + (b ?? 0) + c;
}
