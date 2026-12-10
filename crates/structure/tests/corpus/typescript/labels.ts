// expect: total=20 functions=4 sumOfPrimes=7 unlabeled=6 labeledBreak=4 labeledBlock=3
// rules: fundamental nesting
function sumOfPrimes(max: number): number {
  let total = 0;
  OUT: for (let i = 1; i <= max; ++i) {   // +1
    for (let j = 2; j < i; ++j) {         // +2
      if (i % j === 0) {                  // +3
        continue OUT;                     // +1
      }
    }
    total += i;
  }
  return total;
}

function unlabeled(max: number): number {
  let total = 0;
  for (let i = 1; i <= max; ++i) {        // +1
    for (let j = 2; j < i; ++j) {         // +2
      if (i % j === 0) {                  // +3
        continue;                         // no suma
      }
    }
    total += i;
  }
  return total;
}

function labeledBreak(xs: number[]) {
  a: while (true) {                       // +1
    for (const x of xs) {                 // +2
      break a;                            // +1
    }
  }
}

function labeledBlock(c: boolean) {
  blk: {                                  // un bloque con etiqueta no suma
    if (c) { break blk; }                 // +1 (if) +1 (salto)
  }
  if (c) { }                              // +1
}
