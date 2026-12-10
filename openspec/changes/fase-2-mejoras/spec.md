# Especificación del cambio: mejoras de la lectura de historia

> Palabras clave RFC 2119: DEBE, NO DEBE, DEBERÍA, PUEDE. Continúa la numeración de [`fase-2/spec.md`](../fase-2/spec.md).

---

## F2M-SC-01: Lectura acotada en un repositorio vivo (REQ-06)

**Dado** un repositorio con 3000 commits, 400 de ellos en los 12 meses anteriores al último
**Cuando** se ejecuta `analyze` con la ventana `auto`
**Entonces** el análisis DEBE pedir al adaptador un commit de apoyo y después solo los commits de los 12 meses
**Y** NO DEBE pedir los 3000
**Y** la ventana y los commits usados DEBEN ser idénticos a los de la lectura completa.

## F2M-SC-02: Ampliación al mínimo con lectura acotada (REQ-06)

**Dado** un repositorio con 30 commits en los 12 meses anteriores al último y 120 anteriores
**Cuando** se ejecuta `analyze` con la ventana `auto`
**Entonces** DEBE leer una segunda vez, sin límite de fecha, los 100 commits más recientes
**Y** la ventana DEBE ser `extended_to_min_commits`, idéntica a la de la lectura completa.

## F2M-SC-03: Tope de commits con lectura acotada (REQ-06)

**Dado** un repositorio con 6000 commits en los 12 meses anteriores al último
**Cuando** se ejecuta `analyze` con la ventana `auto`
**Entonces** DEBE pedir como máximo 5001 commits (el tope más uno, para detectar que se superó)
**Y** el motivo DEBE ser `capped_at_max_commits`
**Y** con `--max-commits 50` y un mínimo mayor que el tope, el resultado DEBE ser el mismo que con la lectura completa.

## F2M-SC-04: Repositorios límite (REQ-06)

**Dado** un repositorio sin commits, otro con un solo commit y otro cuyo último commit es de hace tres años
**Cuando** se ejecuta `analyze` con la ventana `auto`
**Entonces** DEBEN comportarse como antes: `no_commits`, ventana de un commit y ventana terminada en el último commit
**Y** NO DEBE haber división por cero ni error.

## F2M-SC-05: Ventana manual con un solo extremo (REQ-06)

**Dado** `--until 2025-06-30` sin `--since`
**Cuando** se ejecuta `analyze`
**Entonces** DEBE pedir solo los 365 días anteriores a esa fecha
**Y** el resultado DEBE ser idéntico al de la lectura completa
**Y** si no hay ningún commit en ese año, la historia DEBE ser `no_commits` (la lectura completa daba una historia «disponible» con 0 commits, a diferencia de cualquier otro intervalo vacío; es la única diferencia observable).

## F2M-SC-06: Equivalencia con la lectura completa (REQ-06, propiedad)

**Dado** cualquier historia sintética, cualquier mínimo y máximo de commits y cualquier solicitud de ventana
**Cuando** se leen los commits con la lectura acotada y con la completa
**Entonces** `select_window` DEBE devolver la misma ventana y los mismos commits en el mismo orden.

## F2M-SC-07: `mailmap` de la configuración del repositorio (RNF-04, REQ-08)

**Dado** un repositorio cuyo `.git/config` define `mailmap.file` apuntando a un archivo fuera del repositorio, y `mailmap.blob` apuntando a un blob del repositorio, ambos con una correspondencia para un autor
**Cuando** se ejecuta `analyze`, con `git` y con `gix`
**Entonces** el nombre del autor NO DEBE cambiar
**Y** una prueba de control DEBE demostrar que `git log` sin la defensa sí aplica esa configuración.

## F2M-SC-08: `.mailmap` del árbol de trabajo (REQ-08)

**Dado** un `.mailmap` regular en la raíz del repositorio, y otro caso en el que `.mailmap` es un enlace simbólico a un archivo externo
**Cuando** se ejecuta `analyze` con `git` y con `gix`
**Entonces** el primero DEBE aplicarse en los dos adaptadores
**Y** el enlace simbólico NO DEBE leerse en ninguno.

## F2M-SC-09: Límite de tiempo en `git` (REQ-18)

**Dado** un programa `git` que no termina
**Cuando** se ejecuta `analyze --git-timeout 1`
**Entonces** el proceso DEBE terminar en un plazo cercano a 1 s y DEBE ser eliminado
**Y** el informe DEBE contener `{"status": "unavailable", "reason": "timed_out"}`
**Y** el recuento de líneas DEBE salir completo, con código de salida 0
**Y** la salida de error DEBERÍA explicar el motivo y sugerir `--max-commits`, `--since`, `--git-timeout` o `--no-history`.

## F2M-SC-10: Una salida parcial no se aprovecha (REQ-18, SC-07)

**Dado** un programa `git` que escribe commits válidos y después no termina
**Cuando** se agota el plazo
**Entonces** la historia DEBE ser `timed_out` y NO DEBE usarse ningún commit leído.

## F2M-SC-11: Plazo desactivado y plazo holgado (REQ-18)

**Dado** `--git-timeout 0` y, aparte, el valor por defecto con un repositorio normal
**Cuando** se ejecuta `analyze`
**Entonces** el análisis DEBE completarse con normalidad en los dos casos, con el mismo informe.

## F2M-SC-12: Límite de tiempo en `gix` (REQ-18)

**Dado** el adaptador `gix` con un plazo de cero segundos
**Cuando** lee la historia de un repositorio con commits
**Entonces** DEBE devolver `timed_out` sin devolver commits
**Y** con el plazo desactivado DEBE devolver la misma historia que sin plazo.

## F2M-SC-13: Esquema y salidas (REQ-04)

**Dado** un informe con historia `timed_out`
**Cuando** se emite en JSON y en terminal
**Entonces** el JSON DEBE cumplir `docs/report-schema.json`
**Y** la terminal DEBE mostrar `History: unavailable (timed out)`
**Y** un motivo desconocido DEBE seguir rechazándose.

## F2M-SC-14: Opción de la CLI (REQ-06)

**Dado** `--git-timeout abc`, `--git-timeout -1` o `--git-timeout 1.5`
**Cuando** se ejecuta `analyze`
**Entonces** DEBE terminar con código 2 y un mensaje que nombre la opción.
