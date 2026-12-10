// expect: total=26 functions=10 all_and=2 all_or=2 mixed_or=4 mixed_long=4 negated=3 grouped_same=2 grouped_other=3 outside=3 cut_by_sum=3
// rules: fundamental sequences
fn all_and(a: bool, b: bool, c: bool, d: bool) { if a && b && c && d { } }
fn all_or(a: bool, b: bool, c: bool, d: bool) { if a || b || c || d { } }
fn mixed_or(a: bool, b: bool, c: bool, d: bool) { if a || b && c || d { } }
fn mixed_long(a: bool, b: bool, c: bool, d: bool, e: bool, f: bool) {
    if a && b && c || d || e && f { }
}
fn negated(a: bool, b: bool, c: bool) { if a && !(b && c) { } }
fn grouped_same(a: bool, b: bool, c: bool) { if a && (b && c) { } }
fn grouped_other(a: bool, b: bool, c: bool) { if a && (b || c) { } }
// Una suma corta la secuencia: lo de dentro del paréntesis es otra.
fn cut_by_sum(a: i32, b: i32, c: i32, d: i32) { if a > 0 && b + (c > 0 && d > 0) { } }
fn outside(a: bool, b: bool) -> bool {
    let x = a && b;                                 // +1
    call(a || b);                                   // +1
    x && b                                          // +1
}
fn call(_v: bool) { }
