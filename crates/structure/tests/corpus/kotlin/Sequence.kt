// expect: total=5 functions=1 sequence=5
// rules: structural
fun sequence(a: Boolean, xs: List<Int>) {
    if (a) { }                          // +1
    for (x in xs) { }                   // +1
    while (a) { }                       // +1
    do { } while (a)                    // +1
    when (xs.size) {                    // +1
        1 -> { }
        else -> { }
    }
}
