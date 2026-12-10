package demo

import kotlin.math.max

/**
 * Documentación KDoc de la clase.
 */
@Suppress("unused")
class Counter(private val start: Int) {
    // Comentario de línea
    private var value = start /* comentario al final */

    /* Comentario de bloque
       /* anidado */
       que sigue abierto */
    fun next(): Int {
        value += 1
        return max(value, start)
    }

    fun banner(): String {
        val raw = """
            // esto no es un comentario
            /* ni esto */
        """
        val name = "Contador \"${value}\" // dentro de una cadena"
        val quote = '/'
        return raw + name + quote
    }
}

fun main() {
    val counter = Counter(1)
    println(counter.next())
}
