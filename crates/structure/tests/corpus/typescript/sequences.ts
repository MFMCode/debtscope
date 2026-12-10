// expect: total=26 functions=11 all_and=2 all_or=2 mixed_or=4 mixed_long=4 negated=3 grouped_same=2 grouped_other=3 cut_by_sum=3 outside=3 nullish=0
// rules: fundamental sequences no_count
function all_and(a: boolean, b: boolean, c: boolean, d: boolean) { if (a && b && c && d) { } }
function all_or(a: boolean, b: boolean, c: boolean, d: boolean) { if (a || b || c || d) { } }
function mixed_or(a: boolean, b: boolean, c: boolean, d: boolean) { if (a || b && c || d) { } }
function mixed_long(a: boolean, b: boolean, c: boolean, d: boolean, e: boolean, f: boolean) {
  if (a && b && c || d || e && f) { }
}
function negated(a: boolean, b: boolean, c: boolean) { if (a && !(b && c)) { } }
function grouped_same(a: boolean, b: boolean, c: boolean) { if (a && (b && c)) { } }
function grouped_other(a: boolean, b: boolean, c: boolean) { if (a && (b || c)) { } }
// Una suma corta la secuencia: lo de dentro del paréntesis es otra.
function cut_by_sum(a: number, b: number, c: number, d: number) { if (a > 0 && b + (c > 0 && d > 0)) { } }
function outside(a: boolean, b: boolean): boolean {
  const x = a && b;                 // +1
  call(a || b);                     // +1
  return x && b;                    // +1
}
function call(v: boolean): void { }
function nullish(a: number | null, b: number, o?: { p: number }) {
  const x = a ?? b;                 // no suma
  const y = o?.p;                   // no suma
}
