---
name: add-secret-rule
description: Añadir a debtscope una regla de detección de secretos (un formato de clave de un proveedor) en el crate secrets. Úsala cuando se pida detectar un tipo nuevo de token, clave o credencial, o cambiar la confianza o el enmascarado de una regla.
---

# Añadir una regla de secreto

Una regla es **una fila de datos** en `RULES` (`crates/secrets/src/rules.rs`). El motor (`engine.rs`) no se toca. Principio que no se negocia: **ningún secreto completo sale nunca** en ninguna salida ni registro (REQ-15.4, SC-03 y ADR-0010).

Aplica TDD con pruebas `req_15_*`.

## Pasos

1. **Solo alta confianza.** La regla debe ser un formato exacto: prefijo conocido, clase de caracteres y longitud, como las de AWS, GitHub o Stripe. Lo que no tenga un formato fijo lo cubre la regla de entropía (`entropy.rs`), que no se amplía con reglas por proveedor.
2. **La fila.** Añade un `Rule` en `RULES` con:
   - `id`, en `snake_case`, estable porque aparece en el JSON;
   - `confidence`;
   - `prefixes`, todos de la misma longitud;
   - `class`, en sintaxis de `regex`;
   - `sample`, los caracteres de la clase con los que las pruebas fabrican claves;
   - `length` y `at_least`;
   - `continues`, la función que dice qué byte pegado convierte la clave en parte de una palabra más larga.

   `regex` no tiene *lookaround*: el límite de palabra se decide con `continues`, no con `\b`.
3. **Pruebas.** Las pruebas de `crates/secrets/tests/rules.rs` recorren `RULES`, así que la fila nueva queda cubierta con casos positivos y negativos:
   - encuentra cada prefijo y enmascara la clave;
   - no la encuentra con un carácter de menos ni con uno pegado a letras o dígitos;
   - no la encuentra si el prefijo cambia de mayúsculas a minúsculas;
   - no la encuentra dentro de una palabra más larga.

   Actualiza el recuento explícito `assert_eq!(RULES.len(), N)` de `req_15_every_rule_compiles_has_a_prefix_and_a_confidence`. Cambia ese número porque crece la tabla, no para debilitar la prueba. Añade casos propios si la regla tiene alguna particularidad.
4. **Datos sintéticos.** Nunca pegues una clave con forma real, ni siquiera inventada. `req_15_no_file_of_the_repository_contains_a_literal_shaped_like_a_secret` (`tests/repository.rs`) recorre todo el repositorio y falla. Construye las claves con los ayudantes `key(rule, prefix)` y `body(...)`, o partiéndolas con `format!` o `concat!`.
5. **Última barrera.** `redact` aplica `RULES` a cualquier texto de salida, así que la regla nueva protege también stdout, stderr y el HTML. Comprueba que `tests/redact.rs` sigue en verde.
6. **Contrato.** En `docs/report-schema.json`, el campo `rule` de un hallazgo es una cadena libre: una regla nueva no cambia el esquema. Si añades campos al hallazgo, sigue la receta «Añadir un campo al informe» de `docs/guia-del-codigo.md` §17.

## Cierre

- Ejecuta `just check` y `cargo mutants -p debtscope-secrets -f crates/secrets/src/rules.rs`.
- Añade el proveedor a la lista del README y a `docs/guia-del-codigo.md` §10.
- Anota en `docs/bitacora.md` cualquier falso positivo encontrado al probar con repositorios reales.
