// expect: total=3 functions=1 quiet=3
// rules: no_count
fun quiet(n: Int, xs: List<Int>?, o: String?): Int {
    val a = o ?: "x"                        // no suma
    val b = xs!!.size                       // no suma
    val c = xs?.size                        // no suma
    try {                                   // no suma
        check(n > 0)
    } finally {                             // no suma
    }
    for (i in 0 until n) {                  // +1
        if (i == 1) { continue }            // +2; `continue` sin etiqueta no suma
        break
    }
    return n
}
