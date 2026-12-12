---
name: adr-writer
description: Redactar un ADR (registro de decisión de arquitectura) de debtscope en docs/adr/ con la plantilla del proyecto. Úsala ante una decisión difícil de revertir (una dependencia, un formato de salida, un umbral, un cambio de alcance o un recorte) o cuando una implementación se aparta de la spec.
---

# Escribir un ADR

Plantilla y reglas: `docs/spec.md` §10. Un ADR explica **por qué**, con las alternativas descartadas. Según la spec, eso vale tanto como el código.

## Cuándo hace falta

- Cambiar algo marcado como **DECIDIDO** en la spec (§5).
- Añadir una dependencia relevante o cambiar el adaptador por defecto.
- Cambiar un valor predeterminado de §4.2 por una medición (calibración).
- Recortar un requisito o apartarse de la spec.

Si dudas entre un ADR y una nota en `docs/bitacora.md`, la pregunta es: ¿costaría deshacerlo? Si cuesta, es un ADR.

## Pasos

1. **Número.** El siguiente libre en `docs/adr/`, por **orden de escritura**, con 4 cifras: `NNNN-titulo-en-minusculas.md`.
2. **Plantilla** (en español; de 300 a 500 palabras sin contar las referencias):

   ```
   # ADR-NNNN: Título

   **Fecha**: AAAA-MM-DD
   **Estado**: Propuesto | Aceptado | Deprecado | Reemplazado por ADR-XXXX

   ## Contexto
   ## Opciones consideradas
   ## Decisión
   ## Justificación
   ## Consecuencias
   **Positivas**
   **Negativas**
   ## Referencias
   ```

3. **Contenido.**
   - **Opciones consideradas:** incluye siempre «no hacer nada». Numera las opciones para poder citarlas en la decisión.
   - **Justificación:** usa datos medidos (tamaños, tiempos, porcentajes sobre repositorios reales) y di cómo se midieron. **No inventes resultados** (regla 4 de la spec): si algo no se ha medido, dilo y márcalo como pendiente.
   - **Consecuencias negativas:** reales, no de relleno.
   - **Referencias:** requisitos (`REQ-NN`), secciones de la spec, otros ADR, `openspec/changes/<fase>/` y pruebas por su nombre.
4. **Inmutabilidad.** Un ADR aceptado no se reescribe ni se borra. Si la decisión cambia, escribe uno nuevo y marca el antiguo como `Reemplazado por ADR-XXXX`; ese es el único cambio permitido en el antiguo.
5. **Enlazar.** Actualiza los sitios que dependen de la decisión:
   - la lista «Escritos» de `docs/spec.md` §10;
   - la sección de la spec afectada;
   - la tabla «Qué ADR cubre qué» de `docs/guia-del-codigo.md` §1;
   - la sección «Documentación» del README.

## Comprobación

- Cuenta las palabras: `wc -w docs/adr/NNNN-*.md`.
- Comprueba que todo enlace relativo apunta a un archivo existente.
- No hagas commit sin petición explícita.
