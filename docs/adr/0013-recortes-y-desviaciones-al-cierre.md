# ADR-0013: Recortes y desviaciones de la spec al cierre

**Fecha**: 2026-12-12
**Estado**: Aceptado. Precisa el ADR-0002 (puertos previstos) sin reemplazarlo.

## Contexto

Tras publicar la v0.1.1, una revisión de la documentación contra el código encontró cuatro desviaciones de la spec sin ADR, que la spec exige para recortar alcance o cambiar algo DECIDIDO:

1. **REQ-11.4:** Markdown, JSON, YAML y TOML quedan siempre fuera de los hotspots, pero no existe la opción para incluirlos («salvo que el Usuario lo pida»).
2. **Puertos (§5.2 y ADR-0002):** no existe el puerto `Analyzer`, y el HTML no es un `Reporter`.
3. **REQ-19.2:** habla de registros `tracing`, pero el binario no usa `tracing`.
4. **§7:** prevé `assert_cmd` para las pruebas de la CLI y un umbral de cobertura en `core` que la CI no aplicaba.

## Opciones consideradas

1. **No hacer nada:** la spec seguiría siendo falsa.
2. **Implementarlo todo:** añadiría alcance al cierre y, en los puertos, abstracciones «por si acaso».
3. **Decidir cada punto:** implementar lo que aporta valor y corregir la spec en lo demás.

## Decisión

Opción 3:

1. **REQ-11.4: se recorta la opción.** Los archivos de datos siguen con historia y autores, pero sin cuadrante (`req_11_data_files_have_history_and_authors_but_no_hotspot`). Los motivos:
   - ningún usuario lo ha pedido;
   - añadir la opción toca `core`, `cli`, el esquema, el terminal y el HTML;
   - un `Cargo.lock` o un `package.json` con mucho churn no es deuda técnica.
2. **Puertos.**
   - **`Analyzer` no se crea.** Dependencias, secretos e higiene reciben entradas distintas (texto con su tipo de manifiesto, texto con su ruta, lista de archivos versionados) y devuelven tipos distintos. Un trait común sería genérico sin una segunda implementación real de la misma forma, que es lo que el ADR-0002 prohíbe.
   - **El HTML no es un `Reporter`:** se genera desde el JSON, no desde `Report` (ADR-0011). `Reporter` tiene dos implementaciones, terminal y JSON.
   - `TrackedFiles` es un puerto que no estaba previsto, con dos implementaciones (`GitCli` y el doble en memoria).
3. **REQ-19.2: no hay registros.** El único texto de diagnóstico son los avisos de la CLI por *stderr*, que no contienen contenido del repositorio (pruebas de `crates/cli/tests/privacy.rs`).
4. **Calidad.**
   - Las pruebas de la CLI ejecutan el binario con `std::process::Command` y `CARGO_BIN_EXE_debtscope`, lo que evita la dependencia `assert_cmd`.
   - El umbral de cobertura de `core` **sí se implementa** en la CI.

## Justificación

Cada punto aplica una regla que ya existía: no añadir alcance (regla 3), no abstraer sin un problema actual (§5) y no añadir dependencias sin motivo (regla 5). El umbral de cobertura cuesta un paso en la CI y protege el crate con la lógica.

## Consecuencias

**Positivas**
- La spec vuelve a describir el código.
- Los puertos que existen tienen todos dos implementaciones.

**Negativas**
- Quien quiera ver los archivos de datos en los hotspots no puede. Recuperarlo exige un ADR nuevo y un cambio de esquema.
- La regla «registros sin contenido del usuario» queda sin mecanismo hasta que existan registros.

## Referencias

- `docs/spec.md` §4.3 (REQ-11 y REQ-19), §5 y §7.
- ADR-0002, ADR-0004 y ADR-0011.
- Pruebas citadas en la decisión.
