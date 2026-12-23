# Entrega del TFM

debtscope es el Trabajo Fin de Máster del Máster de Desarrollo con IA de The Big School.

**Estado:** fases 0 a 5 completadas (la consulta a registros, `--online`, se recortó). `debtscope analyze` cuenta líneas por lenguaje, calcula la complejidad cognitiva de cada función en Rust, Python, TypeScript/JavaScript, Java, Kotlin y Swift, lee las dependencias, busca secretos (siempre enmascarados), puntúa la higiene del repositorio y, si el directorio es un repositorio de Git, calcula hotspots, autores y acoplamiento temporal; emite el informe en terminal y JSON, y `debtscope report` lo convierte en un HTML autocontenido.

| Entregable | Estado |
|---|---|
| Repositorio público | <https://github.com/MFMCode/debtscope> |
| Slides | [PDF](slides.pdf) (fuente en Markdown para [Marp](https://marp.app/): [`docs/entrega/slides.md`](slides.md)) |
| Guion del vídeo (5–8 min) | [`docs/entrega/guion-video.md`](guion-video.md) |
| Vídeo | Adjuntado en el formulario de entrega del TFM (no se publica) |
| Demo (informe HTML de este repositorio) | <https://mfmcode.github.io/debtscope/> (publicada por el workflow de *dogfooding* tras cada release) |
| Release con binarios | [`v0.1.2`](https://github.com/MFMCode/debtscope/releases/tag/v0.1.2): macOS arm64, Linux x86_64 y Windows x86_64, con `SHA256SUMS` |

## Documentos del proceso

- [Verificación de la fase 1](../../openspec/changes/fase-1/verify-report.md)
- [Verificación de la fase 2](../../openspec/changes/fase-2/verify-report.md) y de sus [mejoras](../../openspec/changes/fase-2-mejoras/verify-report.md)
- [Verificación de la fase 3](../../openspec/changes/fase-3/verify-report.md)
- [Verificación de la fase 4](../../openspec/changes/fase-4/verify-report.md)
- [Verificación de la fase 5](../../openspec/changes/fase-5/verify-report.md)
