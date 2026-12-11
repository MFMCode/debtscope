# Política de seguridad

## Versiones con soporte

`debtscope` está en desarrollo y aún no tiene versión estable: solo se corrige la última versión de la rama `main`.

## Cómo comunicar una vulnerabilidad

**No abras un *issue* público** con los detalles. Usa el aviso privado de GitHub:

1. Ve a la pestaña **Security** del repositorio y elige **Report a vulnerability** ([`security/advisories/new`](https://github.com/MFMCode/debtscope/security/advisories/new)).
2. Describe qué ocurre, cómo reproducirlo (un repositorio sintético mínimo basta) y qué efecto tiene.

Si esa opción no está disponible, escribe a la persona propietaria del repositorio por el contacto de su perfil de GitHub, sin incluir los detalles en un canal público.

Es un proyecto personal, mantenido en el tiempo libre: se atiende por **mejor esfuerzo**, sin plazos garantizados. Se agradece que se dé un tiempo razonable para corregir antes de publicar el problema.

## Qué se considera una vulnerabilidad

`debtscope` analiza repositorios de otras personas, así que se toman en serio estos casos (el [modelo de amenazas](docs/threat-model.md) los detalla y enlaza la prueba que cubre cada uno):

- **Fuga de un secreto:** que el valor completo de una clave, o un fragmento suyo de 8 o más caracteres, aparezca en la terminal, el JSON, el *stderr* o un mensaje de error.
- **Ejecución de código del repositorio analizado** (scripts de instalación, `build.rs`, `setup.py`, configuración de `git`…) o de cualquier programa distinto de `git`.
- **Acceso a la red sin que el usuario lo pida.** El binario por defecto no contiene ningún cliente HTTP y no debe hacer ninguna petición.
- **Agotamiento de recursos** con un repositorio o un archivo hostil (pila, memoria o tiempo no acotados, o un cuelgue).
- Que un texto del repositorio (un nombre de archivo, un mensaje de commit, un manifiesto roto) **altere el comportamiento** de la herramienta o de un agente que lea su salida.

## Qué no lo es

- Un falso positivo o un falso negativo de una regla de secretos o de una comprobación de higiene, salvo que permita ocultar un secreto de forma deliberada y sistemática. Los límites conocidos están documentados (L-01 a L-06 y W-12 a W-18 en [`verify-report.md`](openspec/changes/fase-4/verify-report.md)).
- Lo que ya figura como **riesgo aceptado** en el [modelo de amenazas](docs/threat-model.md).
- Un fallo en una dependencia que `cargo deny check` ya señale: se actualiza la dependencia.
