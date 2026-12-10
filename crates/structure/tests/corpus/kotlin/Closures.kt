// expect: total=12 functions=6 plain=2 in_if=4 pure=0 local=2 anonymous=2 anonFun=2
// rules: nested_functions nesting no_count
fun plain(c: Boolean) {
    val r = { if (c) { } }                  // la lambda sube el nivel: if +2
}

fun in_if(c: Boolean) {
    if (c) {                                // +1
        val r = { if (c) { } }              // if +3
    }
}

fun pure(xs: List<Int>): List<Int> = xs.map { it * 2 }

fun local(c: Boolean) {
    fun inner(x: Boolean) {                 // una función local sube el nivel
        if (x) { }                          // +1 +1
    }
}

fun anonymous(c: Boolean) {
    val r = object : Runnable {
        override fun run() {                // el método de un objeto anónimo sube el nivel
            if (c) { }                      // +1 +1
        }
    }
}

fun anonFun(c: Boolean) {
    val f = fun(x: Boolean) {               // una función anónima sube el nivel
        if (x) { }                          // +1 +1
    }
}
