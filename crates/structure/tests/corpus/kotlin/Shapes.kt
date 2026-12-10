// expect: total=5 functions=1 k=5
// rules: structural fundamental nesting no_count
fun k(a: Int?, xs: List<Int>): Int {
    val v = a ?: 0                  // 0
    outer@ for (x in xs) {          // +1
        if (x > v) {                // +2
            break@outer             // +1
        }
    }
    return when (v) {               // +1
        1 -> 1
        else -> 2
    }
}
