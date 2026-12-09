# Propuesta: fase 1, recorrido, conteo y salidas

## Intención

Que `debtscope analyze <ruta>` recorra un repositorio y produzca un informe con la composición del código: lenguajes, archivos, líneas de código, comentarios y líneas en blanco (por lenguaje, por carpeta y por archivo), y los marcadores TODO, FIXME y HACK. El informe se emite en terminal y en JSON versionado. Es la base sobre la que las fases 2 a 5 añaden historia, complejidad, dependencias, secretos e informe HTML.

Requisitos que cubre: REQ-01, REQ-02, REQ-03, REQ-04, REQ-05 y REQ-18 de [`docs/spec.md`](../../../docs/spec.md).

## Alcance

### Dentro
- Recorrido respetando `.gitignore`, `.ignore` y los ignores globales de Git, y excluyendo archivos ocultos por defecto.
- Conteo propio, dirigido por una tabla de datos, para las 8 familias de lenguajes de la spec (más `Dockerfile` y `Makefile` por nombre de archivo).
- Marcadores TODO, FIXME y HACK dentro de comentarios, con archivo y línea.
- Agregación por lenguaje, por carpeta y por archivo.
- Paralelismo con `rayon` y opción `--jobs`.
- Salida determinista en terminal y JSON, con esquema publicado.
- Archivos omitidos y errores por archivo, sin detener el análisis.
- Validación contra `tokei` y un primer benchmark `--jobs 1` frente a `--jobs N`.

### Fuera
- Historia de Git, hotspots, autores y acoplamiento (fase 2).
- Análisis estructural y complejidad (fase 3).
- Dependencias, secretos e higiene (fase 4).
- Informe HTML (fase 5).
- Lenguajes distintos de los 8 de la spec: se añadirán como filas de la tabla.
- Incrustaciones con análisis del lenguaje incrustado (bloques de código en Markdown, o comentarios dentro de `<script>`). El contenido de `<script>` y `<style>` sí se trata como código.

## Enfoque

1. **Núcleo puro** (`debtscope-core`): tabla de lenguajes, detección por nombre de archivo, contador de líneas con máquina de estados, marcadores, agregación y tipos del informe. Sin entrada/salida.
2. **Recorrido y lectura** (`debtscope-scan`, crate nuevo): recorrido con `ignore`, lectura con límites y ejecución en paralelo con `rayon`.
3. **Presentación** (`debtscope-report`, crate nuevo): dos implementaciones del puerto `Reporter`, terminal y JSON.
4. **CLI**: el subcomando `analyze` conecta las piezas.
5. Todo se construye con TDD, tarea a tarea (ver `tasks.md`).

## Riesgos

| Riesgo | Mitigación |
|---|---|
| El contador de comentarios es difícil de hacer bien (cadenas, anidamiento, raw strings) | Máquina de estados dirigida por tabla, casos de borde con tests y oráculo `tokei` |
| Diferencias sistemáticas con `tokei` | Se documentan (Markdown con código incrustado) y se mide la tolerancia de ±2 % |
| La salida cambia con el paralelismo | Orden explícito antes de agregar y test de igualdad byte a byte con `--jobs 1` y `--jobs 8` |
| Diferencias de Windows (`CRLF`, rutas) | Rutas normalizadas a `/`, tests con `CRLF` y CI en tres sistemas |
| Repositorios muy grandes | Procesamiento por archivo, límite de tamaño y benchmark |

## Plan de reversión

La fase solo añade crates y un subcomando. Revertir es eliminar los crates `scan` y `report`, el subcomando `analyze` y las dependencias nuevas de `core`.

## Criterios de éxito

Los de la fase 1 en la sección 11 de la spec:
- Analiza el propio repositorio y un repositorio grande sin fallar.
- Coincide con `tokei` con una tolerancia de ±2 % por lenguaje.
- Un archivo ilegible no rompe el análisis.
- Existe un primer benchmark `--jobs 1` frente a `--jobs N`.
