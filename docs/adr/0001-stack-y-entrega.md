# ADR-0001: Stack y forma de entrega

**Fecha**: 2026-12-09
**Estado**: Aceptado

## Contexto

El TFM exige una aplicación original que demuestre los conocimientos del máster y se pueda revisar con un `README`, un repositorio público, unas slides y un vídeo. Quien corrija probablemente lo probará en un Mac. El curso trabaja sobre todo con TypeScript y Python, así que la elección de lenguaje debe justificarse.

`debtscope` recorre repositorios enteros, lee historiales de Git con decenas de miles de commits, parsea código de varios lenguajes y calcula métricas por archivo. Es trabajo de CPU y de entrada/salida, independiente por archivo, y se ejecuta en local y en CI. No tiene servidor, base de datos ni estado.

## Opciones consideradas

1. **No decidir ahora y prototipar en varios lenguajes.** Retrasa la fase 0 y diluye el esfuerzo del TFM.
2. **Python.** Es el camino más corto y el más cercano al curso, con muchas bibliotecas de análisis. El paralelismo real exige procesos, la distribución de un ejecutable único es más incómoda y destaca menos.
3. **TypeScript sobre Node.** Coincide con buena parte del curso y facilita el informe HTML. El análisis intensivo por archivo y la distribución de un binario autónomo son peores.
4. **Go.** Binario único y concurrencia sencilla, pero el ecosistema de análisis sintáctico y su sistema de tipos aportan menos a los estados explícitos que se quieren modelar.
5. **Rust.** Binario único, paralelismo de datos seguro con `rayon`, tipos algebraicos para representar estados (por ejemplo, complejidad estructural o aproximada) y bibliotecas maduras para recorrer repositorios, leer Git y parsear código con `tree-sitter`.

## Decisión

Se usa **Rust** con un *workspace* de Cargo, una biblioteca de dominio y un binario de línea de comandos. La entrega es un **binario en GitHub Releases** con sumas SHA-256, con `cargo install --git` como alternativa reproducible. Sin servicios, sin base de datos y sin red por defecto.

## Justificación

- El problema se descompone en funciones puras por archivo que se paralelizan sin riesgo de carreras de datos.
- El sistema de tipos permite que los estados inválidos no se puedan representar, lo que encaja con el rigor que pide la especificación.
- Un binario único simplifica que un tercero lo ejecute sin entorno previo.
- Es un diferencial frente a un TFM en Python o TypeScript y exige justificar cada decisión, que es el objetivo del trabajo.

## Consecuencias

**Positivas**
- Rendimiento y consumo de memoria predecibles, y distribución sencilla.
- Herramientas de calidad integradas: formato, `clippy`, pruebas y cobertura.

**Negativas**
- Curva de aprendizaje alta y compilaciones más lentas.
- Las gramáticas de `tree-sitter` exigen un compilador de C al compilar desde el código fuente.
- Los agentes de IA cometen más errores de compilación en Rust; se mitiga con TDD, oráculos externos y revisión independiente.
- Quien corrija puede conocer menos Rust; se mitiga con binarios y un `README` con instalación en tres pasos.

## Referencias

- `docs/spec.md`, secciones 1, 5 y 12.
