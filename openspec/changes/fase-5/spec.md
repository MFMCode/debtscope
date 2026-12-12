# Especificación de la fase 5

Requisitos de `docs/spec.md`: REQ-17 (informe HTML), REQ-20 (distribución), REQ-21 (workflow de ejemplo) y SC-04 (nombre de archivo malicioso).

## 1. Informe HTML (REQ-17)

**Entrada.** El JSON de `analyze` con `schema_version` 4 (el único que se acepta). La lectura valida la forma que necesita y nunca entra en pánico: un campo ausente o de otro tipo es un error con la ruta del campo (`hygiene.checks[2].status`), nunca con su valor.

**Salida.** Un único documento HTML5 (`lang="en"`), determinista (mismo JSON, mismos bytes; sin fechas ni identificadores aleatorios), con CSS en línea y sin JavaScript, imágenes externas, fuentes externas ni enlaces absolutos. Lleva una etiqueta `<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'">`.

**Secciones**, en este orden, cada una con un `<h2>` y un `id`:

| Sección | Contenido |
|---|---|
| `summary` | Herramienta y versión, totales (archivos, código, comentarios, blancos, omitidos, sin reconocer), complejidad estructural, y una línea por bloque (secretos, higiene, historia) con su cifra clave |
| `composition` | Lenguajes (archivos, código, comentarios, blancos) con barra proporcional **y** el valor numérico; carpetas con más código |
| `hotspots` | El *treemap* y la tabla de los 20 hotspots (archivo, cuadrante, puntuación, commits, autor principal y *bus factor*, motivo); el resto en un `<details>` (hasta 200) |
| `authors` | Total y los principales (commits, archivos) |
| `coupling` | Parejas con grado, commits compartidos y si cruzan carpetas |
| `complexity` | Porcentaje estructural, funciones más complejas (valor, longitud, anidamiento) |
| `dependencies` | Totales por ecosistema, manifiestos con sus dependencias sin fijar (en `<details>`), duplicados y errores |
| `secrets` | Totales por confianza y la tabla de hallazgos (regla, confianza, ubicación, valor enmascarado), con los suprimidos |
| `hygiene` | `earned / possible`, el porcentaje y las nueve comprobaciones con su estado y detalle |

Sin historia (`history.status` = `unavailable`), `hotspots`, `authors` y `coupling` dicen el motivo en vez de omitirse.

**Escape (SC-04).** Todo texto procedente del JSON (que viene del repositorio) pasa por una sola función de escape (`&`, `<`, `>`, `"`, `'`) antes de escribirse, en el contenido y en los atributos, y los caracteres de control se muestran como en la terminal (`\x1b`). Nada del JSON llega al documento por otro camino.

**Accesibilidad.** El color nunca es el único canal: cada cuadrante tiene un nombre en texto y un patrón de relleno distinto en el *treemap*, y cada celda y barra lleva su valor numérico. Las tablas tienen `<caption>` y `<th scope>`; el SVG tiene `<title>` y `<desc>`; los colores del texto tienen contraste de al menos 4,5:1 (se comprueba calculándolo).

**Interactividad** solo con `<details>` y `<title>` de SVG.

### 1.1 *Treemap*

Un SVG de 960 × 540 generado en Rust con el algoritmo *squarified*. Una celda por archivo con líneas de código (en gris si no tiene historia), de área proporcional a ellas y agrupada por carpeta de primer nivel; como máximo **300 celdas**: lo que no cabe se agrupa en una celda «other». Cada celda lleva su ruta, cuadrante, puntuación y líneas en un `<title>`, un patrón por cuadrante y, si es lo bastante grande, su nombre. El diseño es una función pura: las celdas caen dentro del rectángulo, no se solapan y la suma de sus áreas es la del rectángulo con un error menor de 1e-6.

## 2. Subcomando `report`

`debtscope report <JSON> [-o <HTML>]`. Lee el JSON (como mucho **64 MiB**); sin `-o`, escribe el HTML en la salida estándar. La salida pasa por `redact`. Códigos de salida: 0 correcto, 1 error (archivo ausente o ilegible, demasiado grande, JSON inválido, versión no soportada, forma incorrecta), 2 uso. Los mensajes de error no contienen contenido del archivo.

## 3. Distribución (REQ-20)

- `.github/workflows/release.yml`, al empujar un tag `v*`: comprueba que el tag coincide con la versión de `Cargo.toml`, compila en *release* con `--locked` para macOS arm64, Linux x86_64 y Windows x86_64, empaqueta con `scripts/package-release.py` (binario, `README.md`, `LICENSE`) y publica en GitHub Releases cada archivo con su `.sha256` y un `SHA256SUMS` común.
- README: instalación en **tres pasos** (descargar con `curl`, comprobar la suma, ejecutar) y `cargo install --git https://github.com/MFMCode/debtscope --locked` como alternativa reproducible; nota de Gatekeeper (`xattr -d com.apple.quarantine`).

## 4. Workflows de ejemplo (REQ-21)

- `examples/github-workflow.yml`: para terceros; descarga el binario de una versión, ejecuta `analyze --format json`, `report` y sube el HTML como artefacto.
- `.github/workflows/dogfood.yml`: el repositorio se analiza a sí mismo (compila desde el código, `fetch-depth: 0`), sube el HTML como artefacto y lo publica en GitHub Pages. Se ejecuta al terminar con éxito `Release` (`workflow_run`, que corre sobre la rama por defecto y por eso puede desplegar en `github-pages`) o a mano, no en cada push. Sin Pages activo, el trabajo de publicación no hace fallar el workflow.

## 5. Entrega

`docs/entrega/slides.md` (10 a 12 láminas: problema, solución, arquitectura, decisiones difíciles, calidad, uso de agentes, demo y trabajo futuro), `docs/entrega/guion-video.md` (5 a 8 minutos, sobre un repositorio sin secretos reales y sobre el propio `debtscope`) y el README completo (descripción, stack, instalación, estructura, funcionalidades, calidad con la tabla REQ → prueba, limitaciones, comparación con herramientas existentes y enlaces a slides, vídeo y demo; los que aún no existan figuran como «pendiente»).

## Escenarios

| Id | Escenario | Verifica |
|---|---|---|
| F5-SC-01 | Dado un JSON v4 completo, el HTML no contiene `<script`, atributos `on…=`, `http://`, `https://`, `src=` ni `<link` | REQ-17.1, 17.4 |
| F5-SC-02 | `report report.json -o report.html` crea el HTML; sin `-o` lo escribe en la salida estándar; ambos son idénticos | REQ-17.1 |
| F5-SC-03 | Están las nueve secciones, en orden y con su `id` | REQ-17.2 |
| F5-SC-04 | Una ruta `<script>alert(1)</script>.js`, un autor `"><img src=x onerror=alert(1)>` y cadenas hostiles en **cada** campo de texto del esquema salen escapadas y no producen ninguna etiqueta ni atributo nuevos | SC-04, REQ-17.3 |
| F5-SC-05 | El *treemap* cumple: celdas dentro, sin solapes, área proporcional, ≤ 300 celdas y «other», determinista | 1.1 |
| F5-SC-06 | Cada cuadrante tiene un patrón y un nombre distintos; cada barra y celda tiene su valor; las tablas tienen `<caption>` y `<th scope>`; el SVG tiene `<title>` y `<desc>`; el contraste del texto es ≥ 4,5:1 | REQ-17.5 |
| F5-SC-07 | Las listas largas van en `<details>` y no hay JavaScript | REQ-17.4 |
| F5-SC-08 | Sin historia, las tres secciones dicen el motivo | 1 |
| F5-SC-09 | JSON inválido, versión 3, campo ausente, tipo incorrecto, archivo ausente, ilegible o de más de 64 MiB: salida 1 y un mensaje sin contenido del archivo | 2 |
| F5-SC-10 | El mismo JSON da el mismo HTML byte a byte, y el JSON de `analyze` con `--jobs 1` y `--jobs 8` da el mismo HTML | 1 |
| F5-SC-11 | Un JSON con hallazgos de secretos: el HTML solo contiene el valor enmascarado; una clave de formato fijo metida a mano en una ruta sale enmascarada (`redact`) | SC-03 |
| F5-SC-12 | Con 20 000 archivos y 5 000 de historia el HTML se genera en menos de 5 s y pesa menos de 8 MiB | RNF |
| F5-SC-13 | El script de empaquetado produce `.tar.gz` o `.zip` con el binario, `README.md` y `LICENSE`, y un `.sha256` que `shasum -c` acepta; rechaza un tag que no coincide con `Cargo.toml` | REQ-20.1 |
| F5-SC-14 | El README tiene la instalación en tres pasos y `cargo install --git` | REQ-20.2 |
| F5-SC-15 | Existen el workflow de ejemplo y el de dogfooding y su sintaxis es válida; el de dogfooding analiza este repositorio | REQ-21.1 |
| F5-SC-16 | El HTML de este repositorio, generado de verdad, se abre sin errores en un navegador (captura) | demo |

## Límites

- **L-01.** El HTML es de una sola página y sin JavaScript: no hay filtros ni ordenación; para eso están las listas en `<details>` y el JSON.
- **L-02.** El *treemap* usa líneas de código como área; un archivo sin historia aparece en gris (sin cuadrante) y uno sin líneas de código no aparece.
- **L-03.** Los binarios no están firmados ni notarizados.
