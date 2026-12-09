# ADR-0002: Arquitectura modular con núcleo puro y puertos justificados

**Fecha**: 2026-12-09
**Estado**: Aceptado

## Contexto

`debtscope` es una herramienta local de un solo usuario. La lógica valiosa (conteo, percentiles, ventana de historia, acoplamiento, puntuaciones) debe ser fácil de probar sin disco, sin Git y sin red. Las partes que cambian por entorno son pocas: la fuente de historia (`git` o `gix`), la forma de presentar el informe, los analizadores y el acceso opcional a registros de paquetes.

El riesgo es doble: no separar nada y acabar con una lógica imposible de probar, o separar de más y acabar con capas y traducciones sin beneficio, en un proyecto con tiempo limitado.

## Opciones consideradas

1. **Un único crate sin fronteras.** Es lo más rápido al principio, pero no permite imponer que la lógica de dominio no dependa de la entrada/salida.
2. **Clean Architecture completa**, con capas y conversión de datos entre cada una. Es mucho código repetitivo para una herramienta sin base de datos ni servidor.
3. **Microservicios o servicio web.** Añade operación y latencia sin ningún problema de escala que lo justifique.
4. **Monolito modular con arquitectura hexagonal ligera.** Un *workspace* con un núcleo puro y adaptadores, y puertos solo donde hay variación real.

## Decisión

Se adopta un **monolito modular** en un *workspace* de Cargo.

- `debtscope-core` es el dominio puro: tipos y funciones sin entrada/salida, sin `unsafe` y sin `unwrap`, `expect` ni `panic`. No depende de ningún otro crate del workspace ni de `tree-sitter`, `gix`, `rayon` ni clientes HTTP.
- Un `trait` nuevo exige **dos implementaciones reales** o un doble de pruebas necesario. Los puertos previstos son `HistorySource`, `Reporter`, `Analyzer` y `RegistryClient`.
- Los crates nacen cuando empieza su fase, no antes.
- Todo lo demás son funciones y tipos.

## Justificación

- Un núcleo puro se prueba con datos sintéticos y con propiedades, y es donde se concentra el rigor (cobertura y mutación).
- Limitar los puertos evita abstracciones "por si acaso".
- La regla de dependencias se puede **comprobar automáticamente**, en lugar de depender de la disciplina.

## Consecuencias

**Positivas**
- La prueba `rnf_05_core_depends_only_on_allowed_crates` falla en CI si `core` añade una dependencia no permitida. Se ha comprobado a propósito añadiendo `rayon`.
- El diseño permite añadir lenguajes, ecosistemas y reglas de secretos como datos o módulos, sin tocar el motor.

**Negativas**
- Cuesta más que un solo crate al principio, y hay que decidir en qué crate cae cada pieza.
- Si un puerto resulta tener una sola implementación, hay que eliminarlo, no mantenerlo.
- La lista de dependencias permitidas de `core` es una decisión que hay que revisar y justificar cada vez que crece.

## Referencias

- `docs/spec.md`, secciones 5, 6 y 7.
- ADR-0001: stack y entrega.
