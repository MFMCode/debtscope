---
name: add-ecosystem
description: Añadir a debtscope un lector de manifiestos o lockfiles (un ecosistema de dependencias nuevo o un formato nuevo de uno existente) en el crate deps. Úsala cuando se pida leer dependencias de otro gestor de paquetes o de otra versión de un lockfile.
---

# Añadir un ecosistema de dependencias

`crates/deps` **solo lee texto**: recibe `&str` y devuelve datos. No abre archivos, no ejecuta `cargo`, `npm`, `pip` ni scripts de compilación, y no usa la red (REQ-13.4, REQ-19 y ADR-0010). El contenido del manifiesto es **entrada hostil**.

Antes de empezar:
- Comprueba que el ecosistema entra en el alcance (spec §3: Rust, Node y Python completos; Gradle y Swift por mejor esfuerzo). Si no, pregunta.
- Aplica TDD con pruebas `req_13_*`.

## Pasos

1. **Clasificar.** Añade la variante en `FileKind` y en `classify(ruta)` (`crates/deps/src/lib.rs`). Si el ecosistema es nuevo, añade también la variante en `Ecosystem` (`crates/core/src/deps.rs`) y su nombre serializado.
2. **Leer.** Crea el lector en `crates/deps/src/<ecosistema>.rs` y despáchalo en `parse(kind, texto)`:
   - Prefiere un analizador real (`toml`, `serde_json`, `saphyr`) a las expresiones regulares. Si solo hay patrones, marca el resultado como `partial`, como Gradle y Swift en `assemble.rs`.
   - Respeta los límites: `MAX_MANIFEST_BYTES`, profundidad y alias de YAML. Con una dependencia nueva, comprueba su licencia, su mantenimiento y que funcione en los tres sistemas operativos, y verifica que `cargo deny check` sigue pasando.
   - Los errores (`malformed`, `unsupported_version`, `too_large`) **nunca citan texto del archivo**: llevan ruta, categoría y, como mucho, línea y columna (`location.rs`).
3. **Fijación.** Define en `crates/deps/src/pin.rs` qué cuenta como `Pin::Exact`, `Range` o `Any` en ese ecosistema.
4. **Ensamblar.** En `crates/deps/src/assemble.rs`:
   - asocia el manifiesto con su lockfile;
   - asigna la versión resuelta;
   - detecta duplicados;
   - cuenta las dependencias «sin fijar y sin lockfile».

   En `locks.rs`, indica si el manifiesto *debería* tener lockfile (lo usa la higiene, REQ-16). En `crates/core/src/hygiene.rs`, indica qué directorios de compilación no deberían estar versionados.
5. **Contrato del informe.** Si añades un valor de `Ecosystem`, también hay que actualizar:
   - el `enum` de `docs/report-schema.json`;
   - `crates/report/src/terminal.rs`;
   - la vista HTML;
   - las instantáneas (`cargo insta review`).

   Si el cambio rompe la compatibilidad, sube `SCHEMA_VERSION` (ADR-0004).
6. **Pruebas.**
   - Corpus en `crates/deps/tests/corpus/<caso>/` con su resultado esperado, una carpeta por versión del formato (como `npm-v1` a `npm-v3`).
   - Casos hostiles en `crates/deps/tests/hostile.rs`: archivo enorme, anidamiento profundo, codificación rota o manifiesto malformado. El análisis debe continuar (REQ-13.5).
   - Si existe un oráculo independiente (como `cargo metadata` o `npm ls`), crea la comparación en vivo con `#[ignore]` en `crates/deps/tests/oracle.rs` y ejecútala con `just oracle-deps <ruta>`.

## Cierre

- Ejecuta `just check` y `cargo mutants -p debtscope-deps -f crates/deps/src/<ecosistema>.rs`.
- Actualiza la lista de ecosistemas del README y `docs/bitacora.md`.
- Si el lector es parcial o hay una decisión difícil de revertir, documéntala en un ADR (skill `adr-writer`).
