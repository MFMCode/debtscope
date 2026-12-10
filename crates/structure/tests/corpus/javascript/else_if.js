// expect: total=12 functions=3 chain=3 in_else=4 mixed=5
// rules: hybrid nesting
function chain(a, b) {
  if (a) { } else if (b) { } else { }             // +1 +1 +1
}

function in_else(a, b) {
  if (a) { } else { if (b) { } }                  // +1 +1 y el interior +1 +1
}

function mixed(a, b, c) {
  if (a) { } else if (b) { if (c) { } } else { }  // +1 +1, interior +2, else +1
}
