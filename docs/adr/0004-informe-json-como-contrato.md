# ADR-0004: El informe JSON como contrato versionado

**Fecha**: 2026-12-09
**Estado**: Aceptado

## Contexto

El informe de `debtscope` lo consumirán varias partes: la salida de terminal, el informe HTML de la fase 5, la integración continua y cualquier herramienta externa. Si su forma cambia sin control, todas se rompen. Además, un informe reproducible (mismo repositorio, mismo resultado) es necesario para poder compararlo y probarlo.

## Opciones consideradas

1. **Solo los tipos de Rust, sin esquema.** Lo más rápido, pero el formato queda definido por accidente y cualquier cambio de código lo altera.
2. **Generar el esquema desde los tipos** (por ejemplo, con `schemars`). Evita la duplicación, pero el esquema deja de ser independiente del código que valida.
3. **JSON con un esquema escrito a mano y validado en las pruebas.**
4. **Otro formato binario** (CBOR, Protocol Buffers). Más compacto, pero ilegible para una persona y poco útil para un TFM que se evalúa leyendo.
5. **No tener contrato y generar el HTML directamente desde el modelo interno.**

## Decisión

Se adopta la opción 3. El informe es un JSON con `schema_version` (hoy 1), descrito en `docs/report-schema.json` (JSON Schema 2020-12) con `additionalProperties: false`. Las rutas son relativas, con `/` como separador, y el esquema rechaza las absolutas, las de Windows y las que incluyen unidad.

La salida es **determinista por construcción**: colecciones ordenadas, `BTreeMap` en lugar de `HashMap`, sin marcas de tiempo ni rutas absolutas, y un único salto de línea final. Una instantánea (`insta`) fija el texto exacto. El HTML de la fase 5 se generará **a partir del JSON** y no del modelo, de modo que se pueda regenerar sin reanalizar.

Cualquier cambio de forma exige actualizar el esquema y subir `schema_version`.

## Justificación

Un esquema independiente es un oráculo: una prueba valida la salida real contra él y comprueba que **rechaza 11 deformaciones** (propiedad añadida o ausente, versión distinta, motivo desconocido, línea 0, contador negativo, ruta absoluta, etcétera). Si el código y el esquema se separan, una de las dos pruebas falla.

## Consecuencias

**Positivas**
- Los consumidores pueden depender del formato y el informe se compara byte a byte entre ejecuciones y entre hilos.
- Permite la orden `debtscope report` de la fase 5 sin duplicar la lógica.

**Negativas**
- La estructura vive en dos sitios, los tipos y el esquema, y cada cambio exige tocar ambos.
- Con `additionalProperties: false`, hasta añadir un campo opcional sube la versión.
- El informe por archivo es grande: unos 1,1 MB para 3233 archivos.

## Referencias

- `docs/report-schema.json` y `crates/report/src/json.rs`.
- `openspec/changes/fase-1/spec.md`, escenarios F1-SC-11 y F1-SC-12.
- ADR-0002: arquitectura y puertos.
