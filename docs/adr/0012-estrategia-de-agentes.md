# ADR-0012: Estrategia de desarrollo con agentes de IA

**Fecha**: 2026-12-12
**Estado**: Aceptado

## Contexto

`debtscope` se construyó casi entero con agentes de IA, y la spec (§9) hace del control de ese trabajo parte del entregable. Los agentes fallan de formas previsibles: pruebas que no comprueban nada, dependencias inventadas y alcance que crece sin pedirlo. Hacía falta que esos fallos se detectaran solos.

## Opciones consideradas

1. **No hacer nada:** revisar a mano lo que produzca el agente. No deja evidencia.
2. **Agente libre con revisión final del diff:** detecta tarde y no ve las pruebas vacías.
3. **Flujo anclado a la spec, con verificación automática y revisión independiente:** cada cambio pasa por propuesta, spec, diseño, tareas y verificación, y las reglas importantes son pruebas.

## Decisión

Opción 3, con estas piezas:

- **Spec-driven:** `docs/spec.md` es la fuente de verdad. Cada fase tiene `openspec/changes/<fase>/` con `proposal.md`, `spec.md`, `design.md`, `tasks.md` y `verify-report.md`.
- **TDD con trazabilidad:** pruebas `req_NN_*`, `docs/implemented-requirements.txt` y una prueba que falla si un requisito implementado no tiene prueba.
- **Reglas como pruebas, no como texto:** dependencias de `core`, toolchain fijado, matriz de gramáticas en la CI, el motor no nombra lenguajes y ningún literal con forma de secreto.
- **Oráculos independientes y mutación:** `tokei`, `git log`, SonarSource, `cargo metadata`, el diferencial `git`/`gix` y `cargo-mutants` para encontrar pruebas que no comprueban nada.
- **`AGENTS.md` y skills** (`.agents/skills/`) para los puntos de extensión: el agente recibe la receta y no la improvisa.
- **Revisión independiente** antes de cerrar cada fase, contrastada y no aceptada sin más, y **bitácora** de lo que salió mal.
- **Subagentes solo para tareas acotadas y largas** (mutación, revisión de solo lectura, piezas puras), con árbol de trabajo y `CARGO_TARGET_DIR` propios, tope de llamadas e informe corto.

## Justificación

Lo que encontró defectos reales fue lo independiente del agente que escribía el código:
- La mutación halló 30 supervivientes con un 97 % de cobertura (fase 1) y una prueba de submódulos vacía (fase 2).
- Los repositorios reales mostraron dos defectos de diseño de la ventana de historia.
- Un revisor externo encontró el `else /* nota */ if` mal contado en tres lenguajes (fase 3).
- La regla de secretos detectó una clave de ejemplo pegada por el propio agente.

Todos están registrados en `docs/bitacora.md`.

## Consecuencias

**Positivas**
- Los fallos típicos del agente se convierten en pruebas rojas, y cada fase deja su matriz requisito → prueba.

**Negativas**
- Más documentos por fase y pasadas de mutación largas: `deps` superó una hora, y dos ejecuciones simultáneas dieron resultados contradictorios.
- Un subagente se atascó 27 minutos sin responder (fase 4).
- Lo que ninguna prueba comprueba se queda sin hacer. Las skills y este ADR faltaban al cerrar la fase 5. La revisión de las fases 1 y 2 consta en la bitácora, pero no en su `verify-report.md`.

## Referencias

- `docs/spec.md` §9 y §11; `AGENTS.md`; `.agents/skills/`.
- `docs/bitacora.md`: ciclos 0 a 2, revisión final de la fase 3, hito 4.1 y cierre de la fase 4.
- ADR-0002 (reglas de arquitectura comprobadas) y ADR-0003 (oráculo `tokei`).
