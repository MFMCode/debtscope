# Guion del vídeo (5–8 minutos, con captura de pantalla)

Objetivo: enseñar que debtscope responde a «¿por dónde empiezo?» y que el proceso (SDD, TDD, oráculos, revisión) está detrás. Duración objetivo: **7 minutos**.

## Antes de grabar

- [ ] Terminal con letra grande, tema claro, 100 columnas, sin notificaciones.
- [ ] `debtscope` instalado como lo haría un tercero (binario de la release o `cargo install --git … --locked`); `debtscope --version` sale bien.
- [ ] **Repositorio de demo sin secretos reales.** Elige un repositorio público conocido, clónalo con historia completa y comprueba **antes** que el bloque `Secrets` sale con 0 hallazgos de confianza alta: `debtscope analyze ./demo | grep -A4 Secrets`. Si saliera algo, cambia de repositorio. No grabes nunca un repositorio privado ni uno con `.env` reales.
- [ ] El informe HTML del propio debtscope ya generado y abierto en el navegador (`report.html`), a ancho de ventana completo.
- [ ] Notas de las slides a mano: [`slides.md`](slides.md).

## Guion

| Min | Qué se ve | Qué se dice |
|---|---|---|
| 0:00–0:30 | Slide 1 y 2 | «Heredas un repositorio. ¿Por dónde empiezas? debtscope lo responde en una pasada, sin red, en un solo binario.» |
| 0:30–1:15 | Terminal: `debtscope --version`, `debtscope analyze ./demo` | Resumen por lenguaje, marcadores, hotspots. «Un hotspot es un archivo complejo **y** que cambia mucho.» Señalar la columna de cuadrante y su motivo en texto. |
| 1:15–2:15 | Terminal: bloques Dependencies, Secrets, Hygiene | «Las claves salen siempre enmascaradas.» Enseñar un hallazgo con el valor enmascarado (`ghp_…[40]`). Higiene: nueve comprobaciones. |
| 2:15–3:30 | `debtscope analyze ./demo --format json > r.json`, `debtscope report r.json -o r.html`, abrir `r.html` | «El JSON es el contrato; el HTML sale de él.» Recorrer el *treemap*: área = líneas, patrón y letra por cuadrante («no depende del color»), pasar el ratón por una celda para ver su `<title>`; abrir un `<details>`. |
| 3:30–4:15 | Informe HTML del propio debtscope | «Lo aplico a sí mismo: unos 320 archivos y 39 000 líneas.» Enseñar los hotspots propios. Si hay Pages activo, enseñar la URL de la demo. |
| 4:15–5:15 | Slides 4 y 5; `docs/adr/` en el editor | Arquitectura: `core` puro, puertos con dos implementaciones, JSON como contrato. Dos decisiones: percentil 0,90 y el tipo `Masked`. |
| 5:15–6:15 | Slides 6 y 7; terminal: `cargo test --workspace` (ya compilado) y un trozo de un informe de mutación | «más de mil pruebas, oráculos externos (`tokei`, `git log`, SonarSource, `cargo metadata`), mutación y un revisor independiente por hito.» |
| 6:15–7:00 | Slides 9 y 10; abrir `docs/bitacora.md` | «Trabajo con agentes bajo SDD y TDD. Un subagente se atascó y de ahí salieron topes de tiempo. Todo está en la bitácora.» |
| 7:00–7:30 | Slide 11 y 12 | Limitaciones honestas (secretos solo en el árbol de trabajo; sin firma) y trabajo futuro. Cierre con la URL del repositorio. |

## Comprobaciones de la grabación

- [ ] Se ve la captura de pantalla completa y se oye claro; ninguna pestaña, ruta ni usuario personal en pantalla.
- [ ] No aparece ningún valor de secreto completo (si un hallazgo real asomara, repetir la toma).
- [ ] Dura entre 5 y 8 minutos.
- [ ] El enlace del vídeo se añade a la tabla «Entrega» del README.
