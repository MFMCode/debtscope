# ADR-0011: Informe HTML desde el JSON, sin JavaScript, con *treemap* propio y escape único

**Fecha**: 2026-12-13
**Estado**: Aceptado. Aplica el ADR-0004 (el informe JSON como contrato versionado): el HTML se genera a partir del JSON y no de los tipos internos. Sustituye la decisión 10 de la especificación (`askama`).

## Contexto

La fase 5 añade el informe HTML (REQ-17): un único archivo que se abre sin red, que enseña el *treemap* de los hotspots y que se puede enviar o publicar. Contiene nombres de archivo, de autor y de dependencia **del repositorio analizado**, es decir, texto que controla un tercero (SC-04). Tiene que ser seguro frente a ese texto, accesible y reproducible byte a byte.

## Opciones consideradas

- **Origen de los datos:** (1) los tipos internos del informe; (2) el JSON de `analyze`.
- **Generación:** (1) `askama` (plantillas); (2) construir el texto en Rust con una función de escape única; (3) concatenar sin más.
- **Interactividad:** (1) JavaScript (filtros, ordenación); (2) solo `<details>` y `<title>` de SVG.
- ***Treemap*:** (1) una biblioteca de gráficos o D3 desde un CDN; (2) el algoritmo *squarified* propio como función pura que produce SVG.
- **Defensa en profundidad:** nada más; o una política de contenido (CSP) en el documento.

## Decisión

- **El HTML sale del JSON (2).** Los tipos de `core` no son `Deserialize`; el JSON es el contrato (ADR-0004) y su esquema ya está validado. `report` lee el JSON con una vista tipada (`html::view`) que acepta solo `schema_version` 4 y, ante un campo ausente o de otro tipo, devuelve un error con la **ruta del campo y nunca su valor**.
- **Sin motor de plantillas (2).** `askama` escapa automáticamente, pero un filtro (`|safe`) lo desactiva en una línea y un revisor no lo ve; aquí el documento es corto y casi todo tablas. Todo texto del JSON se escribe solo a través de `html::escape` (`& < > " '` como entidades; los caracteres de control y de inversión de texto, como `\xNN` o `\u{…}`); los números los formatea el propio código. Una prueba mete una cadena hostil en **cada** campo de texto del esquema y un tokenizador mínimo rechaza cualquier etiqueta o atributo fuera de una lista; otra, de control, comprueba que el propio tokenizador detecta un `<script>`.
- **Sin JavaScript (2).** `<details>` para las listas largas y `<title>` en cada celda del SVG. No hay filtros ni ordenación (L-01); para eso está el JSON.
- ***Treemap* propio (2).** El algoritmo de Bruls, Huizing y van Wijk, implementado como función pura (`html::treemap`) con propiedades (`proptest`) y diseños de referencia calculados por una implementación independiente; el SVG (`html::svg`) tiene un patrón por cuadrante, una letra y el nombre en el `<title>`: el color nunca es el único canal. Hasta 300 celdas; el resto, en «other».
- **CSP en el documento:** `default-src 'none'; style-src 'unsafe-inline'`. Si algún día se escapara algo mal, el navegador no ejecutaría un script ni cargaría un recurso.
- **Última barrera:** `report` pasa el HTML por `secrets::redact` antes de escribirlo, como `analyze` con su salida.

## Justificación

La seguridad no depende de que cada plantilla recuerde escapar: depende de una sola función y de una prueba que ataca todos los campos. Mantener el JSON como única entrada hace que el HTML y el JSON no puedan diferir y que el HTML se pruebe con las mismas instantáneas. El *treemap* es poco código (unas 150 líneas de algoritmo) y evita una dependencia de gráficos. Un SVG en línea no necesita `xmlns` ni red.

## Consecuencias

- **Positivas:** HTML autocontenido y determinista (el mismo JSON da el mismo HTML byte a byte, con cualquier número de hilos); ninguna dependencia nueva en producción (`report` sigue dependiendo solo de `core` y `serde_json`); 20 000 archivos en 0,5 s.
- **Negativas:** no hay filtros ni ordenación; escapar a mano exige disciplina (la prueba hostil la hace obligatoria); `<style>` en línea obliga a `style-src 'unsafe-inline'` en la CSP; el contraste se calcula pero no se ha probado con un lector de pantalla.

## Referencias

- ADR-0004, ADR-0010 y `docs/threat-model.md`.
- Especificación de la fase: `openspec/changes/fase-5/` (spec F5-SC-01 a F5-SC-16, diseño y verificación).
- M. Bruls, K. Huizing y J. van Wijk, «Squarified Treemaps».
