# Everfall: estado y migración del mundo

## ¿Qué funciona?

### Takeaway
Rust ya alcanza `InGame`. Falta demostrar aplicación del estado. Corte 19-12-2026: HEAD `5f682c0f` del 03-12 más cambios locales en STATUS, atlas y bitácora; L21 está fuera del commit. [Estado](../../../docs/archive/logs/status.md) · [L21](../../../docs/archive/logs/carrier-inbound.md#L325)

### Cited Findings
- ADR 0010 congela Python como control. Sus 150 pruebas y bloqueo en el escalón 15 son históricos. `services/AGENTS.md` aún niega la existencia del servidor. Hay cuatro crates y `everfall-netd` alcanzó `InGame` tras corregir la colisión ACK/datos (`e84731d0`). [ADR](../../../docs/adr/0010-rust-authoritative-python-oracle.md) · [Instrucciones](../../../services/AGENTS.md) · [Resultado](../../../docs/archive/logs/status.md#L16) · [Workspace](../../../server/Cargo.toml)
- Python llegó a 26 min con cuerpo e incluye experimentos de posición. Rust lee fixtures al arrancar: decodifica y vuelve a emitir valores capturados. `5f682c0f` repite el registro 1 con nueve fragmentos cada 250 ms y avanza el contador. [Estado](../../../docs/archive/logs/status.md#L10) · [Python](../../../services/world/src/azoth_world/rep.py#L484) · [Carga](../../../server/crates/everfall-net/src/bin/everfall-netd.rs#L415) · [Valores](../../../server/crates/everfall-world/src/ladder.rs#L48) · [L20](../../../docs/archive/logs/carrier-inbound.md#L312)
- Recuento estático: 162 `#[test]` en Rust; 375 `def test_` en world Python y 26 en gateway. STATUS declara 162 aprobadas y Clippy limpio. La comparación cubre 23 registros del plan; otra prueba comprueba una decisión de objetivos y 7.126 bytes de carga tipada sin socket. `check` omite Cargo. [Rust](../../../server/crates/) · [World](../../../services/world/tests/) · [Gateway](../../../services/gateway/tests/) · [STATUS](../../../docs/archive/logs/status.md#L7) · [L20](../../../docs/archive/logs/carrier-inbound.md#L312) · [Diferencial](../../../server/crates/everfall-world/tests/oracle_differential.rs#L310) · [Emisión](../../../server/crates/everfall-world/tests/state_emission.rs#L1) · [CI](../../../.github/workflows/check.yml)

### Inferences
- Medir por separado formato conocido, valor decidido por simulación y efecto observado. [Inventario](../../../research/AGENTS.md)

### Gaps
- Sin ejecutar pruebas, binarios ni cliente ni inspeccionar trazas privadas. Sin porcentaje defendible de migración global.

## ¿Qué trabajo conviene evitar?

### Takeaway
Dos sesiones probaron un ejecutable anterior. Los indicadores de aceptación se contradicen. [L19–L21](../../../docs/archive/logs/carrier-inbound.md#L301)

### Cited Findings
- `stream/` y `stream2/` quedaron invalidadas al fallar la recompilación. En `.azoth/logs/runs/run-20261203-stream3/`: 2.101 envíos tras `InGame`, 1.571 fragmentos de 1.114 B, cero errores de framing, cero `Slice:` y `0x1098`. El único descarte `clientContext == nullptr` también aparece en `python-raw`. [L21](../../../docs/archive/logs/carrier-inbound.md#L325)
- L19 atribuye `0x635` a Rust antes del flujo nuevo (239/1.115 B); L21 lo declara ausente y cita 265/266 B en Python. Discrepan sobre `Slice:` en el control. El atlas solo cierra el contenedor `0x635`; «Next meaning» vuelve al `0x65c` ya identificado en otra build. [L19](../../../docs/archive/logs/carrier-inbound.md#L301) · [L21](../../../docs/archive/logs/carrier-inbound.md#L339) · [Atlas](../../../research/findings/2026-11-01-shared-u64-head-recovered.md) · [Prioridad antigua](../../../research/findings/2026-11-09-0x1033-two-title-vectors.md)
- `38e10005` implementó la hora antes de observar la petición en Rust. Unidad y época pendientes. Otro análisis perdió una pasada: nueve offsets separaban deriva inicial, ninguno distinguía teclas. [Reloj](../../../server/crates/everfall-sim/src/clock.rs#L6) · [L19](../../../docs/archive/logs/carrier-inbound.md#L301) · [Falso positivo](../../../research/findings/2026-10-28-0x658-mismap-javelin-trait.md)

### Inferences
- Tratar identidad y tipo de registro como hipótesis. El descarte común, el volumen enviado y un `0x635` aislado son insuficientes para atribuir causalidad. [Contraste](../../../docs/archive/logs/carrier-inbound.md#L325)

### Gaps
- Sin datos para cuantificar horas perdidas, confirmar una regresión o concluir que se rechazaron todos los registros.

## ¿Cuál es el siguiente hito?

### Takeaway
**Demostrar que el cliente aplica una actualización del jugador local emitida por Rust después de `InGame`.** [Bloqueo](../../../docs/archive/logs/status.md#L30)

### Cited Findings
- Build 1.460.6033.6024067, SHA-256 documentado `97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c`. El plan separa el tick de 20 ms de los plazos de transporte de 4/30 ms. [Build](../../../docs/archive/logs/status.md#L13) · [SHA](../../../reverse/probes/README.md) · [Plan](../../../docs/plans/worldd-restructure.md#L17)

### Inferences
- **P0.** Reconciliar L19 y L21 con igual clasificador, dirección y ventana. Exigir compilación correcta, ruta, fecha, hash del ejecutable y revisión. Invalidar la pareja si Python no muestra aplicación. Registrar primer registro divergente, tipo, ID, secuencia y destino, y tiempo desde `InGame` hasta aplicación, `0x635`, `Slice:` y `0x1098`. [Método](../../../docs/adr/0010-rust-authoritative-python-oracle.md#L16)
- **P1.** Aislar una diferencia por ensayo, documentarla en el atlas con segunda señal y fijar una regresión. **Aceptación propuesta:** dos parejas Python/Rust consecutivas, misma build, 60 s por sesión; en ambas Rust mantiene `InGame`, el cliente confirma la aplicación de al menos una actualización posterior al plan y emite `0x635` en dos ventanas consecutivas de 5 s. Sin evidencia directa queda abierto. Exigir pruebas y Clippy verdes. [Escenarios](../../../docs/adr/0007-testing-doctrine.md) · [Plan](../../../docs/plans/worldd-restructure.md)
- **P2.** Sustituir un valor capturado por una decisión de simulación verificable aprovechando la prueba de objetivos. Mantener Python congelado. Separar luego sesiones por cliente y `worldd` sin alterar la cadencia; medir p99 del tick, incumplimientos de 20 ms y bytes/jugador. [Objetivos](../../../server/crates/everfall-world/tests/objectives_loop.rs) · [Reestructuración](../../../docs/plans/worldd-restructure.md) · [Métricas](../../../docs/archive/logs/plan.md#L74)

### Gaps
- Falta identificar una señal positiva reproducible de aplicación en el control. Ventanas y repeticiones pendientes de calibrar. [L21](../../../docs/archive/logs/carrier-inbound.md#L339)
