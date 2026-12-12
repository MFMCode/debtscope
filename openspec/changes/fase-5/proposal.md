# Fase 5: informe HTML, distribución y entrega

## Por qué

Hasta la fase 4 `debtscope` produce terminal y JSON. La spec (REQ-17, 20 y 21) pide además un **informe HTML autocontenido** que un tercero abra sin instalar nada, un **binario descargable** con sumas SHA-256 y un **workflow de ejemplo**; y la entrega (sección 12) añade README de instalación, slides, guion de vídeo y una demo publicada.

## Qué cambia

1. **`debtscope report report.json -o report.html`** (REQ-17): el HTML se genera **solo desde el JSON** (el JSON es el contrato, ADR-0004). No hay `analyze --format html`.
2. **Informe HTML**: resumen, composición, hotspots con *treemap* en SVG generado en Rust, autores, acoplamiento, complejidad, dependencias, secretos e higiene. Sin JavaScript, sin CDN, sin red; interactividad con `<details>` y `<title>`; el color nunca es el único canal; todo dato del repositorio escapado.
3. **Release** (REQ-20): un workflow desde un tag `v*` publica binarios (macOS arm64 como mínimo; también Linux y Windows) con sumas SHA-256, y el README documenta la instalación en tres pasos y `cargo install --git`.
4. **Workflow de ejemplo** (REQ-21): ejecuta `debtscope` y sube el HTML como artefacto; el propio repositorio lo ejecuta sobre sí mismo (*dogfooding*) y publica la demo en GitHub Pages.
5. **Entrega**: borrador de slides (10 a 12) y guion de vídeo (5 a 8 min) en Markdown, y el README final (comparación con herramientas existentes, tabla REQ → prueba, limitaciones, enlaces).

## Fuera de alcance

`analyze --format html`; JavaScript de cualquier tipo; gráficos distintos del *treemap* (barras y tablas se hacen en HTML y CSS); `--online` (recortado en la fase 4); grabar el vídeo, firmar o notarizar binarios y empaquetadores (Homebrew, `cargo-dist`).

## Decisiones tomadas con el usuario

- Alcance completo, incluida la demo en Pages (consultado con `ask_user`).
- El HTML solo se pide con `report` (consultado con `ask_user`).

## Riesgos

| Riesgo | Mitigación |
|---|---|
| Inyección en el HTML (nombres de archivo, autores, mensajes) | Una única función de escape para texto y atributos, sin concatenar datos en otro sitio; pruebas con cadenas hostiles en **todos** los campos de texto del esquema |
| El HTML filtra un secreto | Solo recibe el JSON ya enmascarado, y la CLI pasa el resultado por `redact` |
| Informe enorme con repositorios grandes | Límites por sección y `<details>` con tope; el *treemap* agrupa lo pequeño en «otros» |
| No poder probar el workflow de release sin publicar | La lógica va en `scripts/package-release.py` (probada en local) y el workflow solo la invoca |
| Demo en Pages exige activar Pages | Se documenta; el workflow no falla si Pages no está activo |
