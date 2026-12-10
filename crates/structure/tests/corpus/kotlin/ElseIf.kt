// expect: total=25 functions=7 chain=3 in_else=4 mixed=5 ladder=4 in_loop=4 mid=2 cond_else_if=3
// rules: hybrid nesting
fun chain(a: Boolean, b: Boolean) {
    if (a) { } else if (b) { } else { }                 // +1 +1 +1
}

fun in_else(a: Boolean, b: Boolean) {
    if (a) { } else { if (b) { } }                      // +1 +1 y el interior +1 +1
}

fun mixed(a: Boolean, b: Boolean, c: Boolean) {
    if (a) { } else if (b) { if (c) { } } else { }      // +1 +1, interior +2, else +1
}

fun ladder(a: Boolean, b: Boolean, c: Boolean) {
    if (a) { } else if (b) { } else if (c) { } else { } // +1 +1 +1 +1
}

fun in_loop(xs: List<Boolean>, a: Boolean) {
    for (x in xs) {                                     // +1
        if (a) { } else { }                             // +2 y else +1
    }
}

fun mid(a: Boolean, b: Boolean) {
    if (a) { } else if (b) { }                          // +1 +1
}

fun cond_else_if(a: Boolean, b: Boolean, c: Boolean) {
    if (a) { } else if (b && c) { }                     // +1 +1 y la secuencia +1
}
