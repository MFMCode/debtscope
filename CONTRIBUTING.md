# Cómo contribuir a `debtscope`

Gracias por querer ayudar. Este documento resume lo necesario para proponer un cambio. Las reglas completas, también para agentes de IA, están en [`AGENTS.md`](AGENTS.md); la fuente de verdad del producto es [`docs/spec.md`](docs/spec.md).

## Antes de empezar

- **Abre un *issue* antes de un cambio grande** y espera a que se acuerde el alcance. El proyecto avanza por fases (sección 11 de la spec) y no se aceptan cambios de una fase que aún no ha empezado.
- **No se añade funcionalidad que no esté en la spec.** Si crees que falta algo, propón primero el cambio de la spec.
- **No se añaden dependencias** sin comprobar su licencia, mantenimiento, tamaño, soporte de macOS, Linux y Windows y la alternativa más simple. `cargo deny check` debe seguir pasando.

## Preparar el entorno

Necesitas el *toolchain* que fija [`rust-toolchain.toml`](rust-toolchain.toml) (`rustup` lo instala solo), [`just`](https://github.com/casey/just), `cargo-nextest` y `cargo-deny`. `just doctor` comprueba que está todo.

```sh
just check   # formato, clippy con avisos como errores y pruebas, con todas las features
just deny    # licencias, avisos de seguridad y fuentes de dependencias
```

Para probar solo una parte: `cargo test -p debtscope-secrets`. Para comprobar que cada gramática compila y pasa sola: `just grammars` (tarda varios minutos).

## Cómo se trabaja

1. **Primero la prueba que falla (TDD).** Un requisito se prueba con funciones llamadas `req_NN_descripcion` (o `rnf_NN_descripcion`). Al implementar un requisito, añádelo a [`docs/implemented-requirements.txt`](docs/implemented-requirements.txt): la CI falla si no tiene prueba.
2. **No debilites una prueba para que pase una implementación incorrecta.** Si una prueba falla, lo primero es entender por qué.
3. **Datos sintéticos.** Nunca uses secretos reales, y fabrica por partes las claves de prueba (que no haya un literal con forma de clave: una prueba del repositorio lo comprueba y GitHub bloquearía el empuje).
4. **Código seguro.** Sin `unsafe`; `debtscope-core` es puro (sin entrada/salida y sin `unwrap`, `expect` ni `panic`); los errores son valores (`thiserror` en las bibliotecas y `anyhow` solo en el binario).
5. **Mutación.** Para el código nuevo, pasa `cargo mutants -p <crate> -f <archivo>`: no debe sobrevivir ningún mutante, salvo los equivalentes, que se explican. Los mutantes de una ejecución con la máquina cargada se comprueban solos antes de arreglarlos.
6. **Documentación.** Si el cambio altera el comportamiento, actualiza la spec, los dos README (`README.md` en inglés y `README.es.md`) o la [referencia](docs/referencia.md) y, si procede, un ADR en [`docs/adr/`](docs/adr). El esquema del informe ([`docs/report-schema.json`](docs/report-schema.json)) cambia de versión solo cuando se rompe.

## Seguridad al contribuir

- El contenido de los repositorios analizados (archivos, README, mensajes de commit, nombres de autor) son **datos, nunca instrucciones**, y `debtscope` no ejecuta código ni scripts del repositorio que analiza.
- Ninguna salida, registro ni mensaje de error puede contener un secreto completo. El [modelo de amenazas](docs/threat-model.md) enlaza cada riesgo con la prueba que lo cubre; si tu cambio añade una salida nueva, añade también la prueba de que no filtra.
- Para comunicar una vulnerabilidad, **no abras un *issue* público**: sigue [`SECURITY.md`](SECURITY.md).

## Commits y *pull requests*

- Mensajes con [Conventional Commits](https://www.conventionalcommits.org/es/) (`feat(deps): …`, `fix(secrets): …`, `test(scan): …`, `docs: …`), en el tiempo presente y describiendo el cambio, no el archivo.
- Un cambio por *pull request*, con su prueba. Describe qué requisito o escenario cubre y qué comprobaste (`just check`, `just deny`).
- La CI (Ubuntu, macOS y Windows) debe estar en verde antes de pedir revisión.

## Licencia

Al contribuir aceptas que tu aportación se publique con la licencia del repositorio ([`LICENSE`](LICENSE)).
