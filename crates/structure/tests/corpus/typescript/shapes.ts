// expect: total=12 functions=1 shapes=12
// rules: structural hybrid fundamental nesting no_count
function shapes(a: number | null, items: number[], cb: () => void): number {
  const v = a ?? 0;                      // 0
  const w = cb?.();                      // 0
  outer: for (const i of items) {        // +1
    for (const j in items) {             // +2
      if (i === j) { continue outer; }   // +3, +1 (continue con etiqueta)
    }
  }
  do { } while (v > 1);                  // +1
  switch (v) { case 1: break; default: break; }   // +1
  items.forEach((x) => { if (x) { } });  // la flecha sube el nivel; if: +2
  return v > 0 ? 1 : 2;                  // +1
}
