// expect: total=9 functions=3 plain=2 in_if=4 chained=3
// rules: structural hybrid nesting
fun plain(a: Boolean, b: Int, c: Int): Int {
    val x = if (a) b else c                 // +1 (if) +1 (else)
    return x
}

fun in_if(p: Boolean, a: Boolean, b: Int, c: Int): Int {
    if (p) {                                // +1
        val x = if (a) b else c             // +2 (if) +1 (else)
        return x
    }
    return 0
}

fun chained(a: Boolean, b: Int, c: Boolean, d: Int, e: Int): Int {
    return if (a) b else if (c) d else e    // +1 +1 +1
}
