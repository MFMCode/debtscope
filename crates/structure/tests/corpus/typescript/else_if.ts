// expect: total=25 functions=7 chain=3 in_else=4 mixed=5 ladder=4 in_loop=4 mid=2 cond_else_if=3
// rules: hybrid nesting
function chain(a: boolean, b: boolean) {
  if (a) { } else if (b) { } else { }             // +1 +1 +1
}

function in_else(a: boolean, b: boolean) {
  if (a) { } else { if (b) { } }                  // +1 +1 y el interior +1 +1
}

function mixed(a: boolean, b: boolean, c: boolean) {
  if (a) { } else if (b) { if (c) { } } else { }  // +1 +1, interior +2, else +1
}

function ladder(a: boolean, b: boolean, c: boolean) {
  if (a) { } else if (b) { } else if (c) { } else { }   // +1 +1 +1 +1
}

function in_loop(xs: boolean[], a: boolean) {
  for (const x of xs) {                           // +1
    if (a) { } else { }                           // +2 y else +1
  }
}

function mid(a: boolean, b: boolean) {
  if (a) { } else if (b) { }                      // +1 +1
}

function cond_else_if(a: boolean, b: boolean, c: boolean) {
  if (a) { } else if (b && c) { }                 // +1 +1 y la secuencia +1
}
