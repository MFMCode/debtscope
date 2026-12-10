// expect: total=20 functions=4 sumOfPrimes=7 unlabeled=6 labeledBreak=4 labeledLambda=3
// rules: fundamental nesting
fun sumOfPrimes(max: Int): Int {
    var total = 0
    outer@ for (i in 1..max) {              // +1
        for (j in 2 until i) {              // +2
            if (i % j == 0) {               // +3
                continue@outer              // +1
            }
        }
        total += i
    }
    return total
}

fun unlabeled(max: Int): Int {
    var total = 0
    for (i in 1..max) {                     // +1
        for (j in 2 until i) {              // +2
            if (i % j == 0) {               // +3
                continue                    // no suma
            }
        }
        total += i
    }
    return total
}

fun labeledBreak(xs: List<Int>) {
    a@ while (true) {                       // +1
        for (x in xs) {                     // +2
            break@a                         // +1
        }
    }
}

// Diferencia conocida: en esta gramática `break@a`, `continue@a` y una expresión con etiqueta
// cualquiera (`run@ { ... }`) son el mismo nodo, así que esta última suma 1 como si fuera un salto.
// SonarSource daría 2 (la lambda sube el nivel y el `if` suma +2).
fun labeledLambda(c: Boolean) {
    run@ { if (c) { } }                     // +1 (etiqueta), if +2
}
