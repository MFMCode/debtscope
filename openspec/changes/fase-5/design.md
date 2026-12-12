# Diseño de la fase 5

## 1. Dónde vive

Todo el HTML va en `crates/report` (ya prevista en la spec: «JSON, HTML y SVG»), **sin dependencias nuevas** (solo `serde_json`, que ya tiene). `core` no cambia: no se añade `Deserialize` a sus tipos, porque el JSON es el contrato y el HTML no debe depender de los tipos internos (si el esquema cambia, el renderizador falla con un error claro en vez de compilar contra tipos que ya no coinciden). `rnf_05` (dependencias permitidas) se amplía para `debtscope-report`.

```
crates/report/src/html/
  mod.rs        render(json: &str) -> Result<String, HtmlError>     API pública
  view.rs       View: el JSON validado y tipado (solo lo que el HTML necesita)
  escape.rs     escape(text) y escape_attr(text): LA única vía de datos al documento
  treemap.rs    squarify(values, rect) -> Vec<Rect>                  función pura
  svg.rs        treemap en SVG (celdas, patrones, <title>, <desc>)
  sections.rs   una función por sección, que devuelve String
  style.rs      el CSS (constante) y los colores con su contraste
```

El CLI llama a `debtscope_report::html::render` y pasa el resultado por `redact`.

## 2. `View`: leer el JSON sin confiar en él

`serde_json::from_str::<Value>` (límite de recursión 128 de `serde_json`) y accesores que devuelven `Result<_, HtmlError>`; el error lleva la **ruta del campo** (`files[3].path`) y la causa (`missing`, `wrong type`, `unsupported schema_version 3`), nunca el valor. Solo se leen los campos que usa el HTML; los demás se ignoran (el esquema ya garantiza que no hay más). `schema_version` distinto de 4 es `UnsupportedVersion`. Los números son `u64`/`f64` finitos; un `NaN` o un valor negativo donde no cabe es `wrong type`.

## 3. Escape

`escape(&str) -> Cow<str>` sustituye `& < > " '` por entidades y los caracteres de control o de inversión de texto por `\xNN` / `\u{…}` (como `printable()` de la terminal; se reutiliza su lógica copiándola a `escape.rs` porque `terminal.rs` la tiene privada y moverla no es de esta fase). **Regla de construcción:** ninguna función de `sections.rs` o `svg.rs` escribe un `&str` con `format!` o `push_str` sin pasar por `escape`; los números se formatean con `{}` de enteros y `{:.1}` de decimales. Una prueba lo comprueba por observación (SC-04 en todos los campos) y otra por inspección del código fuente (ningún `push_str(&…)` de un campo de `View` sin `escape`).

## 4. *Treemap*

`squarify`: el algoritmo de Bruls, Huizing y van Wijk. Entradas: valores `f64 > 0` ordenados de mayor a menor y un rectángulo; salida: un rectángulo por valor, en el mismo orden. Se evalúa fila a fila minimizando la peor razón de aspecto. Casos límite: lista vacía, un solo valor, valores iguales, relación 1e9 entre el mayor y el menor (se fuerza un mínimo de 1e-3 del área para que ninguna celda desaparezca). Propiedades (`proptest`): dentro del rectángulo, sin solapes (con tolerancia de 1e-6), suma de áreas = área total, área proporcional.

Agrupado: las celdas son archivos con líneas de código (en gris y sin letra si no tienen historia), **ordenados por líneas de código descendente y ruta**, hasta 300; el resto se suma en «other». Las celdas se agrupan por carpeta de primer nivel (el rectángulo de cada carpeta se reparte con el mismo algoritmo) y cada una es un `<g>` con su `<title>`, que incluye la carpeta. El patrón por cuadrante (`<pattern>`): `hotspot` rayas diagonales, `active_simple` puntos, `complex_stable` rayas horizontales, `stable` liso; el nombre del cuadrante va en el `<title>` y en una letra (H, A, C, S) dentro de la celda si cabe. Colores y patrones se eligen para que se distingan en escala de grises.

## 5. Secciones

Cada una es `fn(&View) -> String`. Tablas con `<caption>` y `<th scope="col">`; barras con `<div class="bar" style="width:NN.N%">` **y** el número a su lado (el `style` solo lleva un número formateado por nosotros). Listas largas: las primeras N filas en la tabla y hasta 200 más en un `<details><summary>`. Sin `id` derivado de datos: los `id` son constantes.

## 6. CLI

`Command::Report(ReportArgs { input, output })` con `clap`. Lectura acotada con `File::open(...).take(64 MiB + 1)` (como `scan`), UTF-8 estricto. Escritura de `-o` con `fs::write`; sin `-o`, a la salida estándar con el mismo tratamiento de `BrokenPipe` que `analyze`. Los errores de `HtmlError` se muestran como `error: cannot render the report: <ruta>: <causa>`.

## 7. Distribución

`scripts/package-release.py <tag> <target> <binary>`: comprueba que `<tag>` es `v<versión de Cargo.toml>`, crea `debtscope-<tag>-<target>.tar.gz` (o `.zip` en Windows) con el binario, `README.md` y `LICENSE`, y escribe `<archivo>.sha256` en el formato de `shasum -a 256`. `release.yml` solo compila y llama al script; el trabajo final reúne los artefactos, genera `SHA256SUMS` y publica con `gh release create`. Permisos mínimos por trabajo (`contents: write` solo en el de publicar).

## 8. Decisiones

| Id | Decisión | Motivo |
|---|---|---|
| D-01 | El HTML se genera desde el JSON, sin tipos de `core` | El JSON es el contrato; el HTML puede generarse más tarde y en otra máquina |
| D-02 | Una sola función de escape y ninguna ruta de datos fuera de ella | Es lo que SC-04 exige y lo único que se puede comprobar |
| D-03 | Sin JavaScript, ni siquiera para ordenar | Superficie de ataque nula y un informe que se abre en cualquier visor; `<details>` basta |
| D-04 | *Treemap* propio (*squarified*) en Rust, no una biblioteca | Son ~100 líneas; una dependencia más no se justifica (AGENTS.md) |
| D-05 | CSP restrictiva en el propio documento | Defensa en profundidad: aunque el escape fallase, un visor que respete CSP no ejecutaría nada |
| D-06 | `package-release.py` y no lógica en el YAML | El workflow de release no se puede probar sin publicar; el script sí |
| D-07 | Binarios sin firmar | Firmar y notarizar exige cuenta de desarrollador; se documenta `xattr` |

## 9. Pruebas

| Qué | Cómo | Escenarios |
|---|---|---|
| Lectura del JSON | JSON real de `analyze` (el de las instantáneas) y deformaciones | F5-SC-09 |
| Escape | Cadenas hostiles en cada campo de texto, recorriendo el esquema; el documento resultante se analiza con un *tokenizador* mínimo propio de la prueba (cuenta etiquetas y atributos permitidos) | F5-SC-01, 04 |
| *Treemap* | `proptest` y casos límite | F5-SC-05 |
| Accesibilidad | Contraste calculado; patrones distintos; `<caption>`, `<th scope>`, `<title>` | F5-SC-06 |
| Secciones | Instantáneas `insta` del informe de muestra y del informe vacío | F5-SC-03, 07, 08 |
| CLI | E2E con el binario | F5-SC-02, 09, 10, 11 |
| Rendimiento | Informe sintético de 20 000 archivos | F5-SC-12 |
| Navegador | Captura del HTML real de este repositorio (herramientas del navegador) | F5-SC-16 |
| Release | `package-release.py` en local y `shasum -c` | F5-SC-13 |

## 10. Riesgos de diseño

- El tokenizador de la prueba de escape es código de prueba: si es incorrecto, la prueba da una falsa seguridad. Se valida con un control (un documento con `<script>` a propósito debe detectarse).
- `redact` sobre HTML puede tocar un atributo si una clave de formato fijo aparece dentro de él: la sustitución solo introduce `prefijo…[n]`, sin comillas ni `<`, así que no rompe el documento (se prueba).
