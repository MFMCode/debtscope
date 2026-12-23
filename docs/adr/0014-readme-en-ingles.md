# ADR-0014: README en inglés tras la entrega

**Fecha**: 2026-12-23
**Estado**: Aceptado. Modifica la decisión 15 de la spec §5 (idiomas).

## Contexto

La spec (§5, decisión 15) fija que la documentación del proyecto (README, spec, ADR y bitácora) está en español, porque el TFM se evaluaba en español. El TFM ya está entregado y aprobado. A partir de ahora, el repositorio sirve sobre todo como herramienta pública y como muestra de trabajo, y cualquiera que llegue a él lee primero el README.

El resto del producto ya está en inglés: los identificadores, el texto de la CLI, las etiquetas del informe y los mensajes de commit. El README es lo único que encuentra en español quien llega al repositorio o descarga un binario (`scripts/package-release.py` mete `README.md` en cada `.tar.gz` y `.zip`).

## Opciones consideradas

1. **No hacer nada:** el README sigue en español y la herramienta llega a menos gente.
2. **Traducir toda la documentación:** spec, 14 ADR, bitácora, `openspec/`, guía del código y entrega.
3. **Traducir solo el README** y conservar una copia en español (`README.es.md`), con un enlace en cada uno al otro.

## Decisión

Opción 3:

- `README.md` pasa a inglés; `README.es.md` mantiene el contenido en español. Los dos se actualizan a la vez.
- La spec, los ADR, la bitácora, `openspec/` y `docs/entrega/` siguen en español: son el registro de cómo se hizo el TFM y lo que se entregó.
- La referencia, la guía de desarrollo, la de calidad y la del código siguen en español por ahora. Traducirlas es un cambio aparte, que no necesita otro ADR si respeta esta división.
- La prueba `req_20_the_readme_explains_the_install_in_three_steps_and_with_cargo` comprueba los tres pasos, `cargo install --git`, `SHA256SUMS` y `xattr` en **los dos** README.

## Justificación

- El README es la puerta de entrada y el único documento que viaja con el binario; los demás los lee quien ya ha decidido profundizar.
- Los ADR son inmutables (§10), así que traducirlos exigiría reemplazarlos todos sin que cambie ninguna decisión. La spec, la bitácora y `openspec/` son documentos con fecha; reescribirlos borraría lo que se entregó.
- No se ha medido cuánta gente más llega al repositorio con el README en inglés; es una suposición razonable, no un dato.

## Consecuencias

**Positivas**
- Quien no lee español entiende qué hace la herramienta, cómo instalarla y dónde está el detalle.
- Lo que se entregó para el TFM no cambia.

**Negativas**
- Hay dos README que mantener en paralelo. La prueba de instalación vigila los dos, pero solo esa sección; el resto puede divergir sin que falle nada.
- El README en inglés enlaza a documentos en español, y el cambio de idioma al pasar de uno a otro es brusco.

## Referencias

- `docs/spec.md` §5 (decisión 15), §10 y §12; REQ-20.2.
- ADR-0001 (stack y entrega).
- `req_20_the_readme_explains_the_install_in_three_steps_and_with_cargo` en `crates/cli/tests/repo_rules.rs`.
- `scripts/package-release.py`.
