// expect: total=9 functions=7 m=1 ext=2 make=1 free=1 <module>=1
// rules: structural nesting
class S(val a: Int) {
    val x: Int
        get() {                                 // un getter es una unidad: +1
            if (a > 1) { return 1 }
            return 2
        }
    var y = 0
        set(v) {                                // un setter es una unidad: +1
            if (v > 0) { field = v }
        }
    init {
        if (a > 0) { }                          // un bloque `init` va a <module>: +1
    }
    constructor() : this(1) {                   // un constructor secundario es una unidad: +1
        if (a > 0) { }
    }
    fun m(c: Boolean) { if (c) { } }            // +1
    fun String.ext(c: Boolean): Int {
        return if (c) 1 else 2                  // una función de extensión: +1 (if) +1 (else)
    }
    companion object {
        fun make(c: Boolean) { if (c) { } }     // +1
    }
}

fun free(c: Boolean) { if (c) { } }             // +1
