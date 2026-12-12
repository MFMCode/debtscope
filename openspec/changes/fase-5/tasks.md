# Tareas de la fase 5

**Método** (el acordado en la fase 4, con sus lecciones): las tareas parecidas van en un ciclo y un commit; cada tarea deja aquí una línea y el detalle va a `verify-report.md`; mutación una vez por hito y crate, **de a una ejecución cada vez**, con `-j 3`, `--timeout 30` y un tope global; `just check`, la matriz de gramáticas, las mediciones y la mutación las ejecuta un subagente con worktree y `CARGO_TARGET_DIR` propios, tope de ~14 llamadas y respuesta de menos de 30 líneas; nunca `sleep`; los resúmenes al usuario, de 6 a 8 líneas. Lo que sobrevive a una mutación se reproduce a solas antes de arreglarlo.

## Dependencias

```
T-01 view ──┐
T-02 treemap ┼─> T-03 secciones ──> T-04 seguridad y accesibilidad ──┐
            │                  └─> T-05 CLI report ────────────────┴─> T-06 verificación 5.1 (tag fase-5.1)
T-07 empaquetado y release ─┐
T-08 workflows y Pages ─────┼─> T-09 entrega (slides, guion, README) ──> T-10 cierre (tag fase-5)
                            └──(T-08 necesita T-05)
```

T-01 y T-02 son independientes: **T-02 (treemap puro) lo implementa un subagente** con una especificación cerrada, en paralelo con T-01. T-07 es independiente de todo el HTML y se puede hacer mientras corre una verificación.

## Hito 5.1: informe HTML (REQ-17)

### T-01: Lectura del JSON (`html::view`) y escape (`html::escape`)
**Aceptación.** `View` lee el JSON real (el de las instantáneas) y devuelve errores con la ruta del campo para: JSON inválido, `schema_version` 3, campo ausente y tipo incorrecto en **cada** bloque; nunca el valor. `escape` cubre `& < > " '`, control, inversión de texto y no se deja nada sin escapar (propiedad). F5-SC-09 (parte de lectura).

### T-02: *Treemap* (`html::treemap` y `html::svg`) — subagente
**Aceptación.** F5-SC-05 completo; propiedades con `proptest`; casos límite (vacío, uno, iguales, relación 1e9); el SVG lleva `<title>` y `<desc>`, un patrón por cuadrante y el valor de cada celda; cada texto pasa por `escape`; 300 celdas más «other».

### T-03: Secciones y estilo (`html::sections`, `html::style`, `html::render`)
**Aceptación.** F5-SC-03, 07 y 08; las nueve secciones con su `id`; instantáneas `insta` del informe de muestra, del vacío y del que no tiene historia; los colores de `style.rs` con contraste ≥ 4,5:1 calculado en una prueba.

### T-04: Seguridad y accesibilidad
**Aceptación.** F5-SC-01, 04, 06, 10 y 11: el recorrido del esquema con cadenas hostiles en cada campo de texto; el tokenizador de prueba y su control; ningún `<script`, `on…=`, `http`, `src=` ni `<link`; contraste, patrones, `<caption>`, `<th scope>`; determinismo; secretos solo enmascarados.

### T-05: Subcomando `report`
**Aceptación.** F5-SC-02 y 09 completos con el binario; `--help` lo lista; `redact` sobre el resultado; mensajes sin contenido; `docs/implemented-requirements.txt` con REQ-17 al cerrar el hito.

### T-06: Verificación del hito 5.1
**Aceptación.** `verify-report.md` provisional con la matriz REQ-17; F5-SC-12 (rendimiento) y F5-SC-16 (HTML real de este repositorio, `ripgrep` y `cargo`, con captura en un navegador y revisión visual); mutación de `html` (de a una ejecución); revisión de solo lectura con foco en **escape y fugas**; etiqueta `fase-5.1`.

## Hito 5.2: distribución y entrega (REQ-20 y 21)

### T-07: Empaquetado y release
**Aceptación.** F5-SC-13: `scripts/package-release.py` y sus pruebas en local (archivo, `shasum -c`, tag que no coincide); `.github/workflows/release.yml` con sintaxis válida y permisos mínimos; README con la instalación en tres pasos, `cargo install --git` y la nota de Gatekeeper (F5-SC-14).

### T-08: Workflows de ejemplo y demo
**Aceptación.** F5-SC-15: `examples/github-workflow.yml` y `.github/workflows/dogfood.yml` con sintaxis válida (comprobada con un analizador de YAML y, si está disponible, `actionlint`); el de dogfooding compila el binario, analiza el repositorio con `fetch-depth: 0`, sube el HTML y publica en Pages sin fallar si Pages no está activo. Depende de T-05.

### T-09: Entrega
**Aceptación.** `docs/entrega/slides.md` (10 a 12 láminas con las secciones de la spec 12), `docs/entrega/guion-video.md` (5 a 8 minutos, con el repositorio de demo sin secretos reales), README final (comparación con `tokei`, `scc`, `rust-code-analysis`, `gitleaks` y `cloc`; tabla REQ → prueba; limitaciones; enlaces a slides, vídeo y demo, «pendiente» donde no existan). Depende de T-06 y T-08.

### T-10: Cierre
**Aceptación.** ADR-0011 (HTML desde el JSON, sin JavaScript, *treemap* propio, CSP); `verify-report.md` completo y `just verify-names` en verde; spec (secciones 4.2, 10 y 11); matriz de gramáticas; revisión final independiente; mutación final de `html`; bitácora; etiqueta `fase-5`.
