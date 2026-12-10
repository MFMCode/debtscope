// expect: total=7 functions=3 plain=1 in_if=3 chained=3
// rules: structural nesting
function plain(a: boolean, b: number, c: number) {
  const x = a ? b : c;                      // +1
}

function in_if(p: boolean, a: boolean, b: number, c: number) {
  if (p) {                                  // +1
    const x = a ? b : c;                    // +1 +1
  }
}

function chained(a: boolean, b: number, c: boolean, d: number, e: number) {
  return a ? b : c ? d : e;                 // +1 y la segunda +1 +1
}
