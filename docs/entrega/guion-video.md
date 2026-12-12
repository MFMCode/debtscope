# Guion del vídeo (unos 5 minutos, con captura de pantalla)

**Objetivo:** enseñar que debtscope responde a «¿por dónde empiezo?» y que detrás hay un proceso: SDD, TDD, oráculos, revisión y agentes. Duración objetivo: **5 minutos**, el mínimo que pide la spec (de 5 a 8).

**Qué se enseña en directo:** solo el análisis de `ripgrep` en la terminal (1 s) y la demo ya publicada en Pages. No se compila ni se generan informes mientras se graba.

## Antes de grabar

- [ ] **Terminal:** letra grande, tema claro, unas 100 columnas, sin notificaciones. Que el *prompt* no muestre tu usuario ni rutas personales.
- [ ] **debtscope instalado como lo haría un tercero**, con el binario de la release o con `cargo install --git … --locked`. Comprueba que `debtscope --version` da `debtscope 0.1.2`.
- [ ] **Repositorio de demo:** clona `ripgrep` con historia completa (`git clone https://github.com/BurntSushi/ripgrep.git`). Tiene licencia MIT/Unlicense.
- [ ] **Ensaya el análisis una vez:** `debtscope analyze ripgrep`. Comprueba que `Secrets` sale con **0 hallazgos**; si saliera alguno, cambia de repositorio. Nunca grabes un repositorio privado ni uno con `.env` reales.
- [ ] **Pestañas abiertas en el navegador:**
  - la demo, <https://mfmcode.github.io/debtscope/>, a ancho completo;
  - la página de Actions del repositorio, con la última ejecución de CI en verde.
- [ ] **Slides** abiertas en modo presentación: [`slides.md`](slides.md).

## Guion

| Min | Qué se ve | Qué se dice |
|---|---|---|
| 0:00–0:30 | Slides de portada, 1 y 2 | «Heredas un repositorio: ¿por dónde empiezas? debtscope lo responde en una pasada, sin red, con un solo binario.» |
| 0:30–1:45 | Terminal: `debtscope analyze ripgrep`, recorrido con *scroll* | Lenguajes y funciones más complejas. La tabla de hotspots: «`walk.rs` es complejo **y** cambia mucho: por ahí empezaría». Señalar el cuadrante y su motivo en texto. Autores y *bus factor*, y la higiene con su desglose. «Ha tardado un segundo.» |
| 1:45–2:45 | Navegador: la demo de Pages, que es el informe del propio debtscope | «El HTML sale del JSON, sin JavaScript ni red.» *Treemap*: «el área son las líneas, y la letra y el patrón marcan el cuadrante, que no depende del color». Pasar el ratón por una celda para ver su `<title>` y abrir un `<details>`. |
| 2:45–3:30 | Slides 4 y 5 | «`core` es puro, sin entrada ni salida, y el JSON es el contrato.» Dos decisiones: el percentil 0,90 y el tipo `Masked`, que impide que un secreto salga entero ni por error. |
| 3:30–4:15 | Slide 6 y la página de Actions en verde | «Más de mil pruebas, contrastadas con fuentes independientes: `tokei`, `git log` y SonarSource. Mutación, y CI en tres sistemas con umbral de cobertura.» |
| 4:15–5:00 | Slides 9 y 10 | «Trabajé con agentes bajo SDD y TDD.» La historia del workflow de ejemplo: «más de mil pruebas en verde, y el primer repositorio ajeno encontró un fallo; de ahí salió la v0.1.2». El subagente atascado, en una frase. |
| 5:00–5:20 | Slide 12 | Limitaciones: los secretos solo se buscan en el árbol de trabajo, y los binarios no están firmados. Cierre con la URL del repositorio. |

Las slides 3, 7, 8 y 11 no se enseñan en el vídeo, pero siguen en el documento para quien lo lea.

## Comprobaciones de la grabación

- [ ] Se ve la pantalla completa y se oye claro. No aparece ninguna pestaña, ruta ni usuario personal.
- [ ] No aparece ningún valor de secreto completo; si un hallazgo real asomara, repite la toma.
- [ ] Dura entre 5 y 8 minutos.
- [ ] El enlace del vídeo está en la tabla «Entrega» del README.
