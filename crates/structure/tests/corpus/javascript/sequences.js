// expect: total=14 functions=6 all_and=2 grouped_same=2 mixed_long=4 negated=3 outside=3 nullish=0
// rules: fundamental sequences no_count
function all_and(a, b, c, d) { if (a && b && c && d) { } }
function mixed_long(a, b, c, d, e, f) { if (a && b && c || d || e && f) { } }
function grouped_same(a, b, c) { if (a && (b && c)) { } }
function negated(a, b, c) { if (a && !(b && c)) { } }
function outside(a, b) {
  const x = a && b;                 // +1
  call(a || b);                     // +1
  return x && b;                    // +1
}
function nullish(a, b, o) {
  const x = a ?? b;                 // no suma
  const y = o?.p;                   // no suma
}
