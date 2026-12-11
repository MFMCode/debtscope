# ADR-0010: Dependencias, secretos e higiene: lectura de texto, enmascarado por construcción y comprobaciones binarias

**Fecha**: 2026-12-12
**Estado**: Aceptado. Complementa el ADR-0004 (el informe JSON como contrato), que pasa a la versión 4 del esquema, y el ADR-0007 (acceso a Git), del que reutiliza el endurecimiento.

## Contexto

La fase 4 añade tres cosas al informe: las dependencias de cada manifiesto (versiones sin fijar y duplicados), los secretos y una lista de comprobaciones de higiene del repositorio. Las tres leen **datos no confiables** (manifiestos, texto de cualquier archivo, la lista de archivos versionados) y dos tocan información sensible: un secreto que aparezca en una salida es un daño, no un defecto. La herramienta se ejecuta sobre el repositorio de otra persona, a menudo dentro de un agente de IA, así que el texto del repositorio también puede intentar dirigir al agente.

## Opciones consideradas

- **Lectura de manifiestos:** (1) ejecutar el gestor de paquetes (`cargo metadata`, `npm ls`); (2) leer solo el texto con analizadores propios.
- **Enmascarado de secretos:** (1) enmascarar al escribir cada salida; (2) un tipo, `Masked`, que no se puede construir desde un valor; (3) además, una última barrera sobre todo el texto de salida.
- **Reglas:** (1) solo patrones de alta confianza; (2) también entropía; (3) todo por entropía.
- **Higiene:** (1) una nota global con pesos; (2) una lista de comprobaciones binarias, cada una de un punto, con el desglose.
- **YAML (`pnpm-lock.yaml`):** `serde_yaml` (obsoleto), `yaml-rust2` o `saphyr`.
- **Consulta a registros (`--online`):** hacerla en esta fase o dejarla como trabajo futuro.

## Decisión

- **Solo se lee texto (2).** Nunca se ejecuta un gestor de paquetes, un `build.rs`, un `setup.py` ni código del repositorio; las crates `deps` y `secrets` ni siquiera pueden abrir archivos, lanzar procesos ni usar la red (una prueba de repositorio lo exige) y reciben texto y devuelven valores. `cargo metadata` y `npm ls` se usan solo como **oráculos** en las pruebas, no en el producto.
- **YAML con `saphyr` (D-01).** El único de los tres con defensa contra la expansión de alias: un documento con alias anidados cuesta 6 ms con `saphyr` (se rechaza como error de presupuesto) y 9,8 s con `yaml-rust2`.
- **Errores sin texto (D-03).** Un manifiesto que no se puede leer es un error con ruta, categoría cerrada (`malformed`, `unsupported_version`, `too_large`, `unreadable`) y, a lo sumo, línea y columna. Los mensajes de `toml` y de `saphyr` citan el archivo, que puede contener un secreto, y nunca se usan.
- **`pin` y `resolved` separados (D-04).** `pin` describe el requisito (`exact`, `range`, `any`); `resolved`, lo que fija el lockfile; el resumen cuenta aparte lo grave (sin fijar y sin lockfile). Una URL con credenciales nunca se copia a ningún campo.
- **Gradle y Swift por patrón, marcados `partial`.** Un recorrido lineal del texto, sin analizador, y lo que no se reconoce con certeza se omite.
- **El enmascarado es un tipo (2) y además hay una última barrera (3) (D-02).** `Masked` solo se construye con un prefijo fijo de la regla (como mucho 12 caracteres) y una longitud, o con el tipo y el número de líneas de un bloque; una prueba `compile_fail` demuestra que no hay forma de construirlo desde un valor. Pero el informe copia texto del repositorio en otros sitios (el texto de un marcador `TODO` es una línea de comentario entera, y también salen rutas y nombres de dependencia), así que la CLI pasa la terminal, el JSON y el *stderr* por `secrets::redact`, que sustituye cualquier clave de formato fijo, aunque vaya pegada a otros caracteres, por su valor enmascarado.
- **Reglas de alta confianza y entropía (2).** Ocho formatos de prefijo conocido, claves privadas y una regla de entropía de confianza media o baja, solo en asignaciones a nombres que suenan a secreto y con filtros de referencias, identificadores y relleno. Los límites de palabra se comprueban en código (D-05) porque el motor `regex` no tiene *lookaround* y `\b` falla junto a `-` y `_`.
- **Exclusiones por ruta antes de abrir (D-06).** Plantillas (`.env.example`), pruebas, lockfiles, vendorizados y minificados no se leen para secretos; un binario se descarta con sus primeros 8 KiB. Los archivos ocultos se leen para los secretos aunque no se pase `--hidden`, salvo `.git/` y las cachés de herramientas.
- **Higiene binaria (2) (D-07).** Nueve comprobaciones de un punto, sin pesos: `earned / possible` con `possible` igual a las aplicables, y siempre el desglose. El `.gitignore` se juzga con las reglas reales de Git (D-10, solo el de la raíz); los archivos versionados salen de `git ls-files -z` con el mismo endurecimiento que el historial (D-08), y un fallo de `git` que no sea «no es un repositorio» es un `fail`, no un «no aplicable».
- **Manifiestos hasta 16 MiB, sin opción (D-09).**
- **`--online` queda como trabajo futuro.** No se ha implementado la consulta a crates.io, npm y PyPI (REQ-14, deseable): decisión explícita del usuario al cerrar el hito 4.3. El binario por defecto no contiene ningún cliente HTTP y una prueba lo exige; cuando se haga, vivirá detrás de una *feature* que no está por defecto y tendrá su propio ADR.

## Justificación

**Medido.**
- **Oráculos.** El conjunto `(nombre, versión)` de `Cargo.lock` coincide con `cargo metadata --locked --all-features` y el de `package-lock.json` con `npm ls --all --package-lock-only --json` en 6 casos: este repositorio (280 paquetes), `ripgrep` (64), `cargo` (520), un proyecto de React Native real (573) y dos proyectos guardados (35 y 208).
- **Coste de leer los manifiestos.** `ripgrep` 0,19 → 0,18 s y `cargo` 0,84 → 0,77 s (compilación *release*, 8 hilos); un `package-lock.json` de 14,56 MiB cuesta unos 135 MB de memoria (D-09).
- **Coste de buscar secretos en todos los archivos.** `cargo` con 8 hilos 0,51 → 0,54 s y con 1 hilo 1,58 → 1,51 s; `ripgrep` 0,22 → 0,23 s y 0,12 → 0,10 s; memoria +1 a +3 MB. No hizo falta saltar extensiones.
- **Calibración.** Las reglas de alta confianza no dan ningún hallazgo en 1 428 archivos de `ripgrep`, `cargo`, `tokio` y este repositorio. La entropía dio 4 en `cargo`: tres eran falsos positivos y se corrigieron; queda un token de ejemplo de la documentación.
- **Calidad.** Mutación sin supervivientes en `core::deps`, `core::secrets`, `core::hygiene`, `deps::locks` y `secrets`, y con los equivalentes explicados en los lectores de Gradle y Swift (W-12); una revisión de solo lectura por hito encontró 20 defectos reales, todos corregidos con su prueba; 924 pruebas.

## Consecuencias

**Positivas**
- Que un secreto llegue a una salida exige saltarse dos barreras independientes (el tipo y `redact`), y una prueba recorre la terminal, el JSON y el *stderr* de un repositorio con una clave de cada regla, incluidas claves en rutas, nombres de dependencia, comentarios y mensajes de error.
- Un repositorio malicioso no puede ejecutar nada: no se lanza ningún proceso salvo `git`, con la configuración aislada, y las pruebas con entrada hostil (anidamiento, expansión de alias, líneas de 1 MiB) terminan en tiempo acotado.
- Un resultado de higiene siempre trae su desglose y cada fallo se puede discutir.

**Negativas**
- **L-01 a L-06** (spec): un lockfile que no se lee deja sin versión resuelta a sus dependencias; Gradle y Swift no resuelven variables; las transitivas solo se cuentan; solo el árbol de trabajo (un secreto ya borrado y presente en la historia de Git no se detecta); las reglas no cubren todos los proveedores; la higiene solo mira el `.gitignore` de la raíz.
- **W-12 a W-17** (informe de verificación): supervivientes de mutación aceptados en los lectores de Gradle y Swift, la entropía no se enmascara en el texto copiado (W-13) y solo mira literales entre comillas (W-14), y la higiene depende del recorrido y por tanto de los ignores de la máquina (W-15).
- La regla de entropía es la menos fiable: un valor aleatorio entre comillas en un nombre que suena a secreto puede ser una constante inocua.
- Un manifiesto roto no cuenta para la comprobación de lockfiles (W-16).

## Referencias

`openspec/changes/fase-4/` (propuesta, spec, diseño, tareas y `verify-report.md`), `docs/threat-model.md`, ADR-0004, ADR-0007, `docs/bitacora.md`.
