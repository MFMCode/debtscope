// expect: total=9 functions=1 nested=9
// rules: structural nesting
fun nested(c1: Boolean, c2: Boolean) {
    try {
        if (c1) {                           // +1
            for (i in 0 until 10) {         // +2 (nivel 1)
                while (c2) { }              // +3 (nivel 2)
            }
        }
    } catch (e: IllegalStateException) {    // +1
        if (c2) { }                         // +2 (nivel 1)
    }
}
