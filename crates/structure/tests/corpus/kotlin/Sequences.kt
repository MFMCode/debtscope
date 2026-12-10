// expect: total=26 functions=10 all_and=2 all_or=2 mixed_or=4 mixed_long=4 negated=3 grouped_same=2 grouped_other=3 cut_by_sum=3 outside=3
// rules: fundamental sequences
fun all_and(a: Boolean, b: Boolean, c: Boolean, d: Boolean) { if (a && b && c && d) { } }
fun all_or(a: Boolean, b: Boolean, c: Boolean, d: Boolean) { if (a || b || c || d) { } }
fun mixed_or(a: Boolean, b: Boolean, c: Boolean, d: Boolean) { if (a || b && c || d) { } }
fun mixed_long(a: Boolean, b: Boolean, c: Boolean, d: Boolean, e: Boolean, f: Boolean) {
    if (a && b && c || d || e && f) { }
}
fun negated(a: Boolean, b: Boolean, c: Boolean) { if (a && !(b && c)) { } }
fun grouped_same(a: Boolean, b: Boolean, c: Boolean) { if (a && (b && c)) { } }
fun grouped_other(a: Boolean, b: Boolean, c: Boolean) { if (a && (b || c)) { } }
// Una suma corta la secuencia: lo de dentro del paréntesis es otra.
fun cut_by_sum(a: Int, b: Int, c: Int, d: Int) { if (a > 0 && b + (c > 0 && d > 0) > 0) { } }
fun outside(a: Boolean, b: Boolean): Boolean {
    val x = a && b                      // +1
    call(a || b)                        // +1
    return x && b                       // +1
}
fun call(v: Boolean) { }
