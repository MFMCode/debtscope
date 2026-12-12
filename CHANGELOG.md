# Registro de cambios

Los cambios destacables de `debtscope`. El formato sigue [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/) y el proyecto usa [versionado semántico](https://semver.org/lang/es/). La versión del esquema del informe JSON es independiente de esta (ADR-0004).

## [Sin publicar]

## [0.1.2] - 2026-12-12

### Corregido
- `debtscope report` fallaba (`top_functions[0].lines: missing`) cuando la función más compleja era `<module>`, es decir, con código de nivel de módulo en Python, JavaScript o TypeScript. Fallaba igual (`authors: missing`) si en la ventana un archivo solo lo habían tocado bots. El esquema declara opcionales los dos campos, pero el lector del HTML los exigía. Ahora el HTML muestra «-» en esos casos.
- `clippy -D warnings` fallaba en Windows: dos `use` solo eran necesarios en pruebas `#[cfg(unix)]`. La CI pasa ahora `clippy` también en macOS y Windows.

### Documentación
- Skills del proyecto para agentes en `.agents/skills/` (`add-language`, `add-ecosystem`, `add-secret-rule` y `adr-writer`), con su tabla en `AGENTS.md`, y `CLAUDE.md`.
- ADR-0012 (estrategia de desarrollo con agentes) y ADR-0013 (recortes y desviaciones al cierre: la opción de REQ-11.4 se recorta y la spec se corrige donde ya no describía el código).
- La CI exige un umbral de cobertura de líneas en `debtscope-core`.

## [0.1.1] - 2026-12-12

### Corregido
- `debtscope report` acepta JSON en UTF-8 con BOM y en UTF-16, como el que produce la redirección `>` de PowerShell 5.
- Las tablas y el *treemap* del informe HTML se desplazan en pantallas estrechas en lugar de desbordarse.

### Documentación
- Guía del código para quien no conoce Rust (`docs/guia-del-codigo.md`).

## [0.1.0] - 2026-12-12

Primera versión publicada: fases 0 a 5 de la spec.

### Añadido
- `debtscope analyze`:
  - conteo de líneas de código, comentarios y en blanco de 8 familias de lenguajes, con marcadores TODO, FIXME y HACK;
  - salida en terminal y en JSON versionado (esquema 4), determinista con cualquier `--jobs`.
- Historia de Git con adaptadores `git` CLI (por defecto) y `gix` (opcional):
  - ventana `auto`;
  - churn con decaimiento;
  - hotspots por cuadrantes;
  - autores y bus factor;
  - acoplamiento temporal.
- Complejidad cognitiva con `tree-sitter` en Rust, Python, TypeScript/TSX, JavaScript, Java, Kotlin y Swift, con una *feature* por gramática; métricas extra por función.
- Dependencias de Rust, Node y Python (Gradle y Swift, parciales), secretos siempre enmascarados e higiene del repositorio con su puntuación desglosada.
- `debtscope report`: informe HTML autocontenido, sin JavaScript ni recursos externos, generado a partir del JSON.
- Binarios para macOS arm64, Linux x86_64 y Windows x86_64 con `SHA256SUMS`, y un workflow de ejemplo para GitHub Actions.

### Recortado
- La consulta a registros con `--online` (REQ-14; ADR-0010).

[Sin publicar]: https://github.com/MFMCode/debtscope/compare/v0.1.2...HEAD
[0.1.2]: https://github.com/MFMCode/debtscope/compare/v0.1.1...v0.1.2
[0.1.1]: https://github.com/MFMCode/debtscope/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/MFMCode/debtscope/releases/tag/v0.1.0
