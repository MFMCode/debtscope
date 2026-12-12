---
marp: true
theme: default
paginate: true
title: debtscope
---

<!-- Formato Marp (`marp docs/entrega/slides.md`), pero se lee igual como Markdown. Las notas del orador van en comentarios. -->

# debtscope
### ¿Dónde se concentra la deuda técnica de un repositorio?

Una herramienta de línea de comandos en Rust, desarrollada con agentes de IA bajo desarrollo dirigido por especificaciones (SDD), TDD y pruebas con oráculos externos.

TFM · Desarrollo de software asistido por IA

<!-- Presentarse. Idea fuerza: el producto es útil, y el proceso es la parte evaluable. -->

---

## 1. El problema

- La «deuda técnica» se discute con opiniones; los repositorios guardan los datos para medirla.
- Las herramientas existentes miden **una** cosa: líneas (`tokei`, `scc`), métricas por función (`rust-code-analysis`), secretos (`gitleaks`), hotspots (CodeScene, de pago).
- Un equipo que hereda un repositorio quiere una respuesta: **¿por dónde empiezo?**
- Un hotspot es un archivo **complejo y que cambia mucho**: ahí cuesta más cada error.

<!-- Citar Tornhill (hotspots) como idea de partida; la complejidad cognitiva es la de SonarSource. -->

---

## 2. La solución

`debtscope analyze .` en **una pasada, sin red y con salida determinista**:

| Bloque | Qué da |
|---|---|
| Composición | Líneas de código, comentarios y blancos por lenguaje y carpeta (16 lenguajes) |
| Historia de Git | Hotspots por cuadrante, autores y *bus factor*, acoplamiento temporal |
| Complejidad | Cognitiva por función en 7 lenguajes (`tree-sitter`) |
| Dependencias | Rust, Node, Python, Gradle y Swift: sin fijar y duplicados |
| Secretos | Reglas de formato fijo y entropía; **siempre enmascarados** |
| Higiene | 9 comprobaciones de un punto |

Salida: terminal, JSON versionado y un **HTML autocontenido**.

---

## 3. Demo: del repositorio al informe

```sh
debtscope analyze . --format json > report.json
debtscope report report.json -o report.html
```

- Un archivo, **sin JavaScript ni recursos externos**.
- *Treemap* SVG generado en Rust: área = líneas de código; cuadrante por **patrón y letra**, no solo por color.
- Sobre este repositorio: unos 330 archivos y 40 000 líneas de código, en algo más de 1 s con el binario de la release. La demo es ese informe, publicado en Pages.

<!-- En el vídeo no se enseña esta slide: se abre la demo de Pages (guion, minuto 1:45). -->

---

## 4. Arquitectura

```
cli ──► scan ──► structure (tree-sitter)      core: puro, sin E/S
  │       └────► deps · secrets                  ▲
  ├──► history (git CLI | gix) ──────────────────┤
  └──► report (terminal · JSON · HTML) ──────────┘
```

- Monolito modular; `core` **no depende** de nada con E/S (una prueba lo comprueba, RNF-05).
- Puertos solo donde hay dos implementaciones: `HistorySource` con `git` y con `gix`, y una prueba que exige el mismo resultado.
- **El JSON es el contrato**; el HTML se genera desde él (ADR-0004 y 0011).

---

## 5. Decisiones difíciles (13 ADR)

- **Hotspot con percentil 0,90**, no 0,75: con 0,75 salía el 15–19 % de los archivos (ADR-0006).
- **Cada lenguaje es una tabla de datos**: añadir Java, Kotlin y Swift tocó 0 líneas del motor (ADR-0009).
- **El secreto no sale nunca**: un tipo `Masked` que no se puede construir desde el valor completo, más una última barrera sobre la salida (ADR-0010).
- **HTML sin plantillas ni JavaScript**: una única función de escape y una CSP (ADR-0011).
- **Recortar a tiempo**: `--online` (consulta a registros) se descartó por decisión explícita, y el binario no contiene cliente HTTP. Los recortes y desviaciones del cierre están en un ADR propio (ADR-0013).

---

## 6. Calidad: pruebas contra oráculos

- **más de 1000 pruebas** (`cargo test --workspace --all-features`); cada requisito tiene pruebas `req_NN_…` y una regla comprueba que ninguno se quede sin ellas.
- **Oráculos externos**, no solo ejemplos propios:
  - líneas: `tokei` 15.0.0, archivo a archivo, con cada diferencia explicada;
  - historia: `git log --name-only` y dos adaptadores que deben coincidir;
  - complejidad: los totales publicados por SonarSource y un recorrido independiente;
  - dependencias: `cargo metadata` y `npm ls` (coincidencia total en 6 casos).
- CI en Ubuntu, macOS y Windows, con `clippy` en los tres; `cargo-deny`; cobertura del 98 %, con un umbral del 97 % en `core` que la CI hace cumplir.

---

## 7. Calidad: mutación y revisión independiente

- **`cargo-mutants`** sobre cada pieza nueva: los supervivientes obligan a escribir una prueba o a justificar que son equivalentes (en `html`: 4 equivalentes).
- Un revisor **distinto del autor**, de solo lectura, en cada hito: en las fases 4 y 5 encontró **35 defectos reales** (desbordes, fugas posibles, incumplimientos de la spec) y todos se corrigieron con su prueba.
- Los informes de verificación citan nombres de prueba y un script comprueba que existen (`just verify-names`).

<!-- Mensaje: los tests generados por agentes se vigilan con mutación y con un segundo par de ojos. -->

---

## 8. Seguridad por diseño

- Entrada **no confiable**: nombres de archivo, autores y manifiestos vienen de un tercero (modelo de amenazas en `docs/threat-model.md`).
- Sin red por defecto; nunca se ejecuta código del repositorio analizado; análisis iterativo y con plazos.
- Una cadena hostil (`<script>`, `onerror=`, secuencias de escape de terminal) en **cada** campo del esquema sale inerte en terminal, JSON y HTML.
- Los errores dicen **dónde** falló un archivo, nunca **qué** contenía.

---

## 9. Cómo trabajé con agentes de IA

- **SDD:** propuesta, especificación con escenarios, diseño y tareas con criterios de aceptación antes de escribir código (`openspec/changes/fase-N/`).
- **TDD:** la prueba que falla primero; **a propósito se comprobó que las reglas fallan**.
- **Subagentes con un contrato cerrado:** especificación, árbol de trabajo aparte, tope de llamadas, plazo y informe corto.
- **Control del coste:** tareas agrupadas por dependencias, comprobaciones largas delegadas, sin esperas con `sleep`, una mutación a la vez.
- Todo queda en la [bitácora](../bitacora.md): lo pedido, lo verificado, lo que salió mal.

---

## 10. Lo que salió mal (y lo que aprendí)

- Un subagente **se atascó** y tuve que terminar su trabajo: ahora hay topes de tiempo y de herramientas, y el informe de lo hecho antes que la espera.
- Ejecutar mutación en paralelo con directorios compartidos dio **resultados contradictorios**: se repite en serie y solo sobre lo que cambió.
- Una prueba mía con una clave de ejemplo **la detectó la propia regla del repositorio** contra secretos: la barrera funciona también con quien la escribe.
- **Más de mil pruebas en verde, y el primer repositorio ajeno encontró un fallo.** El workflow de ejemplo, ejecutado por primera vez sobre un script de Python, hizo fallar `report`: el lector del HTML exigía un campo que el esquema declara opcional. Ahora una prueba quita cada campo opcional y exige que el informe se lea. De ahí salió la v0.1.2.
- Los agentes aciertan en lo que se les da cerrado; lo que no se especifica, lo inventan.

---

## 11. Limitaciones honestas

- Solo busca secretos en el árbol de trabajo, no en toda la historia (`gitleaks` sí).
- Gradle y Swift se leen por patrón: marcados como parciales.
- El HTML no tiene filtros ni ordenación, y no se ha probado con un lector de pantalla.
- Binarios sin firmar ni notarizar: macOS los bloquea la primera vez y se desbloquean con `xattr`, como indica el README (verificado).
- Rendimiento medido en una sola máquina.

---

## 12. Trabajo futuro y cierre

- `--online`: versiones y avisos de los registros, con doble de pruebas sin red.
- Secretos en la historia; más ecosistemas (Go, Maven); firma y notarización.
- Configuración por archivo y umbrales por equipo.

**Repositorio:** <https://github.com/MFMCode/debtscope> · **Demo:** <https://mfmcode.github.io/debtscope/> · **Release:** v0.1.2 · **Vídeo:** ver README

¿Preguntas?
