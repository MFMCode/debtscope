# Especificación del cambio: fase 3

> Palabras clave RFC 2119: DEBE, NO DEBE, DEBERÍA, PUEDE.
> Cada escenario enlaza con los requisitos de [`docs/spec.md`](../../../docs/spec.md).
> La métrica es la *Cognitive Complexity* de SonarSource (G. Ann Campbell, versión 1.7, 29 de agosto de 2023). Esta spec la describe con palabras propias y fija los **totales** publicados como oráculo. Todo el código de los ejemplos está escrito para este proyecto: reproduce la estructura de control de los ejemplos publicados, pero no su texto.

---

## 1. Reglas del cálculo (válidas en todos los lenguajes)

La complejidad de una **unidad** es la suma de los incrementos de las estructuras que contiene. Una unidad es una *función de nivel superior* (método, constructor, función libre) o el código que queda fuera de cualquier función (`<module>`).

| Tipo | Qué suma | Estructuras |
|---|---|---|
| **Estructural** | `+1` y **además** `+nivel`, donde `nivel` es el nivel de anidamiento donde está la estructura (0 si está al principio de la unidad) | condicional (`if`, ternario), selección múltiple (`switch`, `match`, `when`), bucles, `catch` |
| **Híbrida** | `+1`, sin añadir el nivel | `else if` y `else` |
| **Fundamental** | `+1` | salto con etiqueta (`break`/`continue` con etiqueta) y cada **secuencia de operadores lógicos binarios** |

**Nivel de anidamiento.** Sube en 1 dentro del cuerpo de toda estructura estructural o híbrida y dentro de toda función anidada o expresión lambda (también las que no suman nada). `try` y `finally` **no** lo suben.

**Secuencias lógicas.** Se recorren los operadores `&&` y `||` (`and` y `or` en Python) de una expresión booleana en el orden del código: suma 1 el primero y 1 más cada vez que el operador **cambia**. Los paréntesis son transparentes; la negación, una llamada o cualquier otro operador **cortan** la expresión y la de dentro empieza otra secuencia.

**Funciones anidadas.** No suman por sí mismas, pero suben el nivel, y su complejidad se suma a la de la función que las contiene.

**No suman nunca:** la recursión (diferencia conocida D-01 con SonarSource, que suma 1 por cada función de un ciclo de llamadas), `try`, `finally`, la propia función, `return` y salidas tempranas, `break` y `continue` sin etiqueta, las ramas individuales de un `switch`, `match` o `when`, los operadores de coalescencia nula y de propagación (`??`, `?.`, `?` de Rust, `?:` de Kotlin) y `await`.

**Agregación.** El valor de un archivo es la suma de todas sus unidades (`<module>` incluido). La *peor función* es la unidad de mayor valor; si hay empate, la que empieza antes.

## 2. Qué es cada cosa en cada lenguaje

| Lenguaje | Estructurales | Híbridas | Fundamentales | Suben el nivel además de las anteriores | No suman (además de la lista general) |
|---|---|---|---|---|---|
| **Rust** | `if` (también `if let`), `match`, `for`, `while` (también `while let`), `loop`, `let … else` | `else if`, `else` | `break 'e`, `continue 'e`, `&&`, `\|\|` | `\|x\| …` (cierres), `fn` anidadas | guardas de `match`, `async`, `unsafe`, el contenido de las macros (solo *tokens*) |
| **Python** | `if`, expresión condicional (`x if c else y`), `match`, `for`, `while`, `except` (también `except*`) | `elif`, `else` del `if` | `and`, `or` | `lambda`, `def` anidadas | `with`, `assert`, `else` de `for`, `while` y `try`, comprensiones y generadores |
| **TypeScript y JavaScript** | `if`, `?:`, `switch`, `for`, `for…in`, `for…of`, `for await`, `while`, `do…while`, `catch` | `else if`, `else` | `break e`, `continue e`, `&&`, `\|\|` | funciones, flechas, métodos de objetos y de clases anidados | `&&=`, `\|\|=`, `??=`, decoradores, JSX |
| **Java** (3.2) | `if`, `?:`, `switch` (sentencia y expresión), `for`, `for` mejorado, `while`, `do…while`, `catch` | `else if`, `else` | `break e`, `continue e`, `&&`, `\|\|` | lambdas, clases anónimas, métodos locales | `synchronized` |
| **Kotlin** (3.2) | `if`, `when`, `for`, `while`, `do…while`, `catch` | `else if`, `else` | `break@e`, `continue@e`, `&&`, `\|\|` | lambdas, funciones locales | `!!`, ramas de `when` |
| **Swift** (3.2) | `if` (también `if let`), `guard`, `switch`, `for`, `while`, `repeat…while`, `catch`, `?:` | `else if`, `else` | `break e`, `continue e`, `&&`, `\|\|` | cierres, funciones locales | `try`, `try?`, `defer`, `do` |

**Funciones.** Rust: `fn`, métodos y cierres. Python: `def`, `async def` y `lambda`. TypeScript y JavaScript: declaraciones, expresiones, flechas, generadores, métodos, `get`/`set` y constructores. Java, Kotlin y Swift: métodos, constructores y funciones libres. Un cierre o lambda de nivel superior es una unidad; su nombre es el de la variable a la que se asigna o `<anonymous>`.

**TypeScript frente a JavaScript.** `.ts`, `.mts` y `.cts` usan la gramática de TypeScript; `.tsx`, la de TSX; `.js`, `.mjs`, `.cjs` y `.jsx`, la de JavaScript.

## 3. Forma del informe (esquema versión 3)

Cada archivo de código (los lenguajes que no son datos) gana `complexity`:

```json
{"kind": "structural", "value": 7, "functions": 2,
 "worst": {"name": "parse", "line": 12, "value": 5}, "partial": false}

{"kind": "approximate", "value": 30, "reason": "no_grammar"}
```

- `value` es la suma del archivo; `functions` cuenta las funciones de nivel superior (sin `<module>`); `worst` es `null` si el valor es 0.
- `reason`: `no_grammar` (el lenguaje no tiene gramática), `feature_disabled` (la gramática no se compiló) o `timeout` (el análisis superó el límite). En `approximate`, `value` son las líneas de código.
- `summary.complexity`: `{"structural_files": 3, "approximate_files": 1, "structural_percent": 75.0, "partial_files": 0}`.
- `top_functions`: las 20 funciones más complejas del repositorio, `[{"path", "name", "line", "value", "max_nesting"}]` (más `lines` salvo en `<module>`), por valor descendente, después ruta y línea. No incluye archivos generados ni vendorizados (spec 4.2, punto 4), igual que los hotspots; esos archivos conservan su complejidad en `files` y cuentan en `summary.complexity`.
- Los archivos de datos (Markdown, JSON, YAML y TOML) no llevan `complexity`.

---

## F3-SC-01: Función sin estructuras (REQ-10.1)

**Dado** una función `fn plain(a: i32) -> i32 { a + 1 }`
**Cuando** se calcula su complejidad
**Entonces** DEBE ser 0, el archivo DEBE tener `functions = 1` y `worst = null`.

## F3-SC-02: Estructuras sin anidar (REQ-10.1)

**Dado** una función con un `if`, un `for`, un `while` y un `match` seguidos, sin anidar
**Cuando** se calcula su complejidad
**Entonces** DEBE ser 4.
**Y** el mismo escenario con `if`, `for`, `while` y `match` de Python, o con `if`, `for`, `while` y `switch` de TypeScript, DEBE dar 4.

## F3-SC-03: Anidamiento, equivalente al ejemplo `myMethod` (total publicado: 9)

**Dado** en Rust:
```rust
fn nested(c1: bool, c2: bool, r: Result<(), ()>) {
    if c1 {                          // +1
        for _ in 0..10 {             // +2 (nivel 1)
            while c2 { }             // +3 (nivel 2)
        }
    }
    match r {                        // +1 (hace de catch)
        Err(_) => { if c2 { } }      // +2 (nivel 1)
        _ => {}
    }
}
```
**Entonces** DEBE dar 9.
**Y** la versión de Python con `try … except` (el `try` no suma) y la de TypeScript con `try … catch` DEBEN dar 9.

## F3-SC-04: `else if`, `else` y anidamiento (REQ-10.1)

**Dado** `if a { } else if b { } else { }`
**Entonces** DEBE dar 3 (el `if` más las dos híbridas).
**Y** `if a { } else { if b { } }` DEBE dar 4: el `if` interior está en el nivel 1 porque el cuerpo del `else` sube el nivel y recibe `+1+1`.
**Y** `elif` de Python se comporta como `else if`.

## F3-SC-05: Secuencias de operadores lógicos (REQ-10.1)

**Dado** las siguientes condiciones, cada una dentro de un `if` (que suma 1):

| Condición | Total |
|---|---|
| `a && b && c && d` | 2 |
| `a \|\| b \|\| c \|\| d` | 2 |
| `a \|\| b && c \|\| d` | 4 |
| `a && b && c \|\| d \|\| e && f` | 4 |
| `a && !(b && c)` | 3 |
| `a && (b && c)` | 2 |
| `a && (b \|\| c)` | 3 |

**Entonces** DEBEN dar esos totales en todos los lenguajes (en Python con `and`, `or` y `not`).
**Y** una secuencia fuera de una condición (`let x = a && b;`, un `return`, un argumento) DEBE sumar 1.
**Y** `a ?? b`, `a?.b` y `a?` NO DEBEN sumar.

## F3-SC-06: Saltos con etiqueta, equivalente a `sumOfPrimes` (total publicado: 7)

**Dado** en Rust:
```rust
fn sum_of_primes(max: u32) -> u32 {
    let mut total = 0;
    'out: for i in 1..=max {         // +1
        for j in 2..i {              // +2
            if i % j == 0 {          // +3
                continue 'out;       // +1
            }
        }
        total += i;
    }
    total
}
```
**Entonces** DEBE dar 7, igual que las versiones de TypeScript (`continue out`), Java, Kotlin y Swift.
**Y** sin etiqueta (`continue` a secas) DEBE dar 6.
**Y** Python, que no tiene etiquetas, DEBE dar 6.

## F3-SC-07: Selección múltiple, equivalente a `getWords` (total publicado: 1)

**Dado** un `match` de Rust con cuatro ramas, un `switch` de TypeScript con tres `case` y un `default`, y un `match` de Python con cuatro `case`
**Entonces** cada uno DEBE dar 1.

## F3-SC-08: Funciones anidadas y cierres, equivalente a `myMethod2` (total publicado: 2)

**Dado** `fn f(c: bool) { let r = || { if c { } }; }` y sus equivalentes (flecha de TypeScript, `def` anidada de Python)
**Entonces** DEBE dar 2: el cierre sube el nivel a 1 y el `if` suma `+1+1`.
**Y** el mismo cierre dentro de un `if` (`if c { let r = || { if c { } }; }`) DEBE dar 4, igual que el ejemplo publicado del `#if` (total 1 + 3).
**Y** un cierre sin estructuras (`.map(|x| x * 2)`) NO DEBE sumar.

## F3-SC-09: Ternarios y expresiones condicionales (REQ-10.1)

**Dado** en TypeScript `const x = a ? b : c;`
**Entonces** DEBE dar 1.
**Y** `if (p) { const x = a ? b : c; }` DEBE dar 3.
**Y** `a ? b : c ? d : e` DEBE dar 3 (la segunda condición está anidada en la primera).
**Y** en Python `x if c else y` DEBE comportarse igual.
**Y** en Rust, `let x = if c { 1 } else { 2 };` DEBE dar 2 (el `if` y el `else`).

## F3-SC-10: Lo que no suma (REQ-10.1)

**Dado** una función de cada lenguaje que, además de las estructuras que sí suman, usa construcciones de la lista de «no suman»: en Rust, `?`, `.await`, `return`, `break` y `continue` sin etiqueta, ramas de `match` y guardas sin operadores lógicos; en Python, `try`, `finally`, `with`, `assert`, comprensiones y el `else` de un `for`; en TypeScript, `??`, `?.`, `await`, `case` y `try`
**Entonces** el total DEBE ser exactamente el de las estructuras que sí suman, y 0 si no hay ninguna.

## F3-SC-11: Python, ejemplo con todas las variantes (REQ-10.1)

**Dado**
```python
def f(xs, a, b):
    for x in xs:            # +1
        pass
    else:                   # 0
        pass
    try:                    # 0
        pass
    except (A, B):          # +1 (un solo except aunque capture varios tipos)
        pass
    except C:               # +1
        pass
    else:                   # 0
        pass
    finally:                # 0
        pass
    ys = [x for x in xs if x]   # 0
    z = a if b else 0           # +1
```
**Entonces** DEBE dar 4.

## F3-SC-12: Rust, ejemplo con las formas propias (REQ-10.1)

**Dado**
```rust
fn shapes(x: Option<i32>, v: Vec<i32>) -> i32 {
    let Some(n) = x else { return 0 };          // +1
    loop { break; }                              // +1
    while let Some(_) = v.first() { break; }     // +1
    if let Some(m) = x { } else { }              // +1 (if) +1 (else)
    let r = match x {                            // +1
        Some(k) if k > 0 && k < 9 => 1,          //  +1 (&&; la guarda no suma)
        _ => 2,
    };
    println!("{}", if n > 0 { 1 } else { 2 });   // 0 (contenido de una macro)
    r
}
```
**Entonces** DEBE dar 7.

## F3-SC-13: TypeScript y JavaScript, ejemplo con las formas propias (REQ-10.1)

**Dado**
```ts
function shapes(a: number | null, items: number[], cb: () => void): number {
  const v = a ?? 0;                      // 0
  const w = cb?.();                      // 0
  outer: for (const i of items) {        // +1
    for (const j in items) {             // +2
      if (i === j) { continue outer; }   // +3, +1 (continue con etiqueta)
    }
  }
  do { } while (v > 1);                  // +1
  switch (v) { case 1: break; default: break; }   // +1
  items.forEach((x) => { if (x) { } });  // la flecha sube el nivel; if: +2
  return v > 0 ? 1 : 2;                  // +1
}
```
**Entonces** DEBE dar 12.

## F3-SC-14: Agregación por archivo (REQ-10.4)

**Dado** un archivo con tres funciones de valores 3, 0 y 5, y una sentencia `if` fuera de cualquier función
**Cuando** se calcula la complejidad del archivo
**Entonces** `value` DEBE ser 9 (3 + 0 + 5 + 1 de `<module>`), `functions` DEBE ser 3 y `worst` DEBE ser la función de valor 5 con su nombre y su línea de inicio.
**Y** si `<module>` fuera la unidad de mayor valor, `worst.name` DEBE ser `<module>`.
**Y** con dos funciones empatadas en el máximo, `worst` DEBE ser la que empieza antes.
**Y** las funciones anidadas NO DEBEN aparecer como funciones aparte: suman a la que las contiene.
**Y** los métodos de una `impl`, `class` o `trait` DEBEN ser unidades independientes.

## F3-SC-15: Errores de sintaxis (REQ-10.5)

**Dado** un archivo Rust con una función correcta de valor 1 y otra con llaves sin cerrar
**Cuando** se ejecuta `analyze`
**Entonces** el análisis DEBE terminar con éxito
**Y** el archivo DEBE tener `kind = structural` y `partial = true`
**Y** su valor DEBE incluir al menos la función correcta
**Y** `summary.complexity.partial_files` DEBE contarlo.
**Y** un archivo `.rs` que es prosa o contenido binario DEBE terminar con éxito, sin pánico, como `partial` o como `approximate`.

## F3-SC-16: Entrada hostil (RNF-04, REQ-18)

**Dado** cuatro archivos de código por lenguaje: 1 MiB de `(`; 20 000 `if` anidados; una sola línea de 1 MiB; 20 000 niveles de corchetes
**Cuando** se ejecuta `analyze`
**Entonces** cada archivo DEBE procesarse sin pánico, sin desbordar la pila y sin tardar más de 5 s
**Y** si el análisis de uno supera esos 5 s, el archivo DEBE pasar a `approximate` con `reason = timeout`
**Y** el análisis completo DEBE terminar con código 0.
**Y** los contadores DEBEN saturar en lugar de desbordar (u64).

## F3-SC-17: Gramática ausente o desactivada (REQ-10.3, REQ-11.1)

**Dado** archivos de Shell, CSS, HTML, `Dockerfile` y `Makefile`
**Entonces** su complejidad DEBE ser `approximate`, igual a sus líneas de código, con `reason = no_grammar`.
**Y** con el proyecto compilado sin la *feature* de Python, los archivos `.py` DEBEN ser `approximate` con `reason = feature_disabled` y los demás lenguajes NO DEBEN verse afectados.
**Y** cada *feature* DEBE poder activarse sola (`--no-default-features --features rust`, y así con las demás).

## F3-SC-18: Los hotspots usan la nueva métrica (REQ-07, REQ-11)

**Dado** dos archivos de código con el mismo churn: A, de 400 líneas y complejidad 3, y B, de 80 líneas y complejidad 40
**Cuando** se calculan los hotspots
**Entonces** B DEBE quedar por encima de A, al contrario que con la complejidad aproximada
**Y** el motivo del cuadrante DEBE terminar en `(cognitive complexity)`
**Y** un archivo `approximate` (por ejemplo, un script Shell) DEBE seguir en su propio grupo de percentiles (SC-05).

## F3-SC-19: Resumen y marca por archivo (REQ-11.3)

**Dado** tres archivos Rust analizables y un script Shell
**Cuando** se emite el informe
**Entonces** cada archivo de código DEBE llevar `complexity` con su `kind`
**Y** `summary.complexity` DEBE indicar `structural_files = 3`, `approximate_files = 1` y `structural_percent = 75.0`
**Y** los archivos de datos NO DEBEN llevar `complexity` ni contar en el porcentaje.
**Y** la terminal DEBE mostrar una línea con el porcentaje y los archivos parciales.

## F3-SC-20: Funciones más complejas (REQ-10.4)

**Dado** un repositorio con 30 funciones
**Cuando** se emite el informe
**Entonces** `top_functions` DEBE contener las 20 de mayor valor, ordenadas por valor descendente y después por ruta y línea
**Y** la terminal DEBE mostrar las 10 primeras con su valor, su archivo, su línea y su nombre.

## F3-SC-21: Determinismo y esquema (REQ-04, SC-07)

**Dado** un repositorio sintético con archivos de los tres lenguajes
**Cuando** se ejecuta `analyze --format json` con `--jobs 1` y con `--jobs 8`
**Entonces** el JSON DEBE ser idéntico byte a byte
**Y** DEBE cumplir `docs/report-schema.json` con `schema_version` 3
**Y** el esquema DEBE rechazar deformaciones: `kind` desconocido, valor negativo, `reason` desconocido, `partial` en un `approximate`, `reason` en un `structural`, un `worst` con línea 0 y un `top_functions` de más de 20 elementos.

## F3-SC-22: Oráculo con los ejemplos publicados (hito 3.1)

**Dado** los ejemplos publicados por SonarSource, reescritos por el proyecto en cada lenguaje con la misma estructura de control
**Cuando** se calcula su complejidad
**Entonces** DEBEN dar los totales publicados:

| Ejemplo | Total | Lenguajes |
|---|---|---|
| `getWords` | 1 | Rust, Python, TypeScript |
| `sumOfPrimes` | 7 (6 en Python, sin etiquetas) | Rust, Python, TypeScript |
| `myMethod` | 9 | Rust, Python, TypeScript |
| `myMethod2` | 2 | Rust, Python, TypeScript |
| secuencias lógicas | 4 y 3 | Rust, Python, TypeScript |
| `overriddenSymbolFrom` | 19 | Rust, Python, TypeScript |
| `addVersion` | 35 | Rust, Python, TypeScript |
| `toRegexp` | 20 | Rust, Python, TypeScript |
| `save` (JavaScript) | 20 | TypeScript y JavaScript |

**Y** en Rust, `catch` DEBE reescribirse como un `if let Err(_) = …`, que suma igual, y `while (true)` como `loop`; `synchronized` no tiene equivalente ni coste, y `try` tampoco suma.
**Y** cada reescritura DEBE conservar la forma de control (estructuras, anidamiento y operadores) y NO DEBE copiar el texto original.

## F3-SC-23: Tabla de datos, no lógica (REQ-10.2)

**Dado** el crate `debtscope-structure`
**Entonces** una prueba DEBE comprobar que **cada nombre de nodo** de cada tabla existe en su gramática, de modo que renombrar un nodo en una actualización de gramática falle en lugar de puntuar mal
**Y** una prueba DEBE comprobar que el código del **motor** no contiene nombres de lenguajes ni de gramáticas
**Y** una prueba DEBE comprobar que **cada lenguaje tiene un caso de corpus para cada regla** de la sección 1 (estructural, híbrida, fundamental, nivel, secuencias, funciones anidadas, lo que no suma), y que falle si se añade un lenguaje sin él.

## F3-SC-24: Java, Kotlin y Swift sin tocar el motor (hito 3.2)

**Dado** las tablas de Java, Kotlin y Swift
**Entonces** añadirlas NO DEBE modificar **ninguna línea** del motor (se comprueba con el `diff` y se registra en el informe de verificación)
**Y** Java DEBE dar los totales de la tabla de F3-SC-22 (`getWords`, `sumOfPrimes`, `myMethod`, `myMethod2`, secuencias, `overriddenSymbolFrom` 19, `addVersion` 35 y `toRegexp` 20)
**Y** Kotlin:
```kotlin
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
```
DEBE dar 5
**Y** Swift:
```swift
func s(_ a: Int?, _ xs: [Int]) -> Int {
    let v = a ?? 0                          // 0
    guard v > 0 else { return 0 }           // +1
    outer: for x in xs {                    // +1
        if x > v { break outer }            // +2, +1
    }
    repeat { } while v > 1                  // +1
    switch v { case 1: return 1; default: return 2 }   // +1
}
```
DEBE dar 7.

## F3-SC-25: Métricas extra por función (REQ-12, hito 3.3, deseable)

**Dado** la función del escenario F3-SC-03
**Cuando** se calculan las métricas extra
**Entonces** `worst` DEBERÍA incluir `lines` (de la primera a la última línea de la función, ambas incluidas) y `max_nesting` (el nivel más profundo alcanzado, aquí 3)
**Y** DEBERÍAN estar también en cada entrada de `top_functions`; `lines` falta en `<module>`, que no es un bloque contiguo
**Y** desactivarlas o cambiarlas NO DEBE alterar ningún `score`, `percentile` ni cuadrante.

## F3-SC-26: Calibración del umbral (spec 4.2, punto 8)

**Dado** `ripgrep`, `tokio` y `cargo` con la complejidad cognitiva
**Cuando** se mide el porcentaje de archivos elegibles clasificados como hotspot con 0,90
**Entonces** el resultado DEBERÍA estar entre el 3 % y el 10 %
**Y** si no lo está, el valor por defecto DEBE ajustarse
**Y** las mediciones, antes y después, DEBEN quedar registradas en un ADR.

## F3-SC-27: Rendimiento y tamaño (RNF-01)

**Dado** `ripgrep` y `cargo`
**Cuando** se mide el análisis completo sin historia, con `--jobs 1` y con `--jobs 8`
**Entonces** los tiempos y la memoria DEBEN registrarse en la bitácora frente a los de la fase 2
**Y** el análisis de `cargo` NO DEBERÍA superar los 10 s con 8 hilos
**Y** el tamaño del binario y el tiempo de compilación con cada gramática, sola y con todas, DEBEN registrarse en un ADR (decisión 14 de la spec).
