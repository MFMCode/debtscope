// expect: total=6 functions=2 outer=4 o2=2
// rules: nesting nested_functions
fun outer(a: Boolean) {
    if (a) {                                    // +1
        fun inner(c: Boolean) {                 // sube el nivel
            if (c) { }                          // +1 +2
        }
    }
}

fun o2() {
    fun inner(c: Boolean) {
        if (c) { }                              // +1 +1
    }
}
