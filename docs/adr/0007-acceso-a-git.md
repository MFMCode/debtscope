# ADR-0007: Acceso a Git: `git` CLI por defecto y `gix` opcional

**Fecha**: 2026-12-10
**Estado**: Aceptado

## Contexto

La fase 2 necesita, por cada commit, autor, fecha y líneas añadidas y borradas por archivo, con renombrados y `.mailmap`. El repositorio analizado es **entrada no confiable**: su configuración no debe ejecutar programas ni sus mensajes entrar en el análisis.

## Opciones consideradas

1. **`git` CLI** con `git log --numstat -z`.
2. **`gix`** (Rust puro).
3. **`git2`** (enlace a `libgit2`, escrito en C).
4. **No leer la historia.**

## Decisión

El adaptador por defecto es **`git` CLI**. **`gix`** es un segundo adaptador, tras la *feature* `gix` (opción `--git-backend gix`), y una prueba diferencial exige que devuelvan exactamente lo mismo. `git2` se descarta.

## Justificación

Medido en un Apple M1 Pro, con caché caliente, 5 ejecuciones:

| Repositorio | `git` CLI | `gix` | Informe |
|---|---|---|---|
| `cargo` (5000 commits) | 2,82 s, 183 MB | 3,10 s, 88 MB | idéntico byte a byte |
| `ripgrep` (2315) | 0,56 s, 89 MB | 0,62 s, 34 MB | idéntico |

- Las dos listas de commits coinciden campo a campo en 16 escenarios sintéticos (renombrados, merges, binarios, enlaces, submódulos, `.mailmap`, subcarpetas) y en cuatro reales, **salvo los commits que empatan en el tiempo del último del tope**, que el contrato no ordena.
- `gix` añade 89 crates al `Cargo.lock`, unos 2 MB de binario (2,3 → 5,5 MB) y 85 s de CPU de compilación, y arrastra `uluru` con licencia MPL-2.0 (excepción en `deny.toml`). `git2` exigiría compilar C.
- La comparación halló dos detalles: `git log -- ruta` oculta por defecto los commits de ramas que la fusión descartó (se añadió `--full-history`) y `gix` ignora archivos vacíos al detectar renombrados salvo con `track_empty`.

## Consecuencias

**Positivas**
- Sin `gix` el binario es pequeño y compila deprisa; con `gix` no hace falta tener `git` instalado.
- `git` se ejecuta sin shell, con `--no-ext-diff`, `core.fsmonitor=false`, configuración global desactivada, sin pedir el mensaje y **sin red** (`GIT_NO_LAZY_FETCH`: sin ello, un clon parcial descargaría blobs durante el análisis); hay pruebas con configuración hostil y con clon parcial, cada una con su control.

**Negativas**
- El adaptador por defecto necesita `git` en el `PATH`; si falta, la historia queda «no disponible».
- Con 24 000 commits, más del 90 % del tiempo es `git`. Mejora medida y pendiente: pedir antes la fecha del último commit para limitar `--since`.
- La memoria de ambos es de unos 190 MB con 5000 commits de hasta 50 archivos, porque cada ruta se guarda como `String`.

## Referencias

- `crates/history/` y `crates/history/tests/differential.rs`; `just differential <ruta>`.
- `docs/bitacora.md`, «Ciclo 2».
- ADR-0002: arquitectura y puertos.
