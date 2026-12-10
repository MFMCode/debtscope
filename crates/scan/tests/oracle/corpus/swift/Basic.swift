import Foundation

/// Documentación de la estructura.
@available(iOS 15, *)
struct Counter {
    // Comentario de línea
    private var value: Int = 0 /* comentario al final */

    /* Comentario de bloque
       /* anidado */
       que sigue abierto */
    mutating func next() -> Int {
        value += 1
        return value
    }

    func banner() -> String {
        let raw = """
            // esto no es un comentario
            /* ni esto */
            """
        let name = "Contador \(value) // dentro de una cadena"
        return raw + name
    }
}

#if DEBUG
let counter = Counter()
#endif
