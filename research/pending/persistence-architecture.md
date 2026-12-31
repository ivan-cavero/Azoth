---
id: pending-persistence-architecture
title: Validar persistencia y recuperación por mundo
area: server-core
priority: later
state: dropped
blocked_by:
system: persistence
sources: [run-20261226-gateway-character-store]
---

[Propuesta](../docs/persistence.md) pendiente de implementación. Primero importar metadatos
y bajas en una base de prueba. Con un mundo por proceso, demostrar entrada, cierre y reinicio
con identidad estable por mundo aunque cambie el actor. Rechazar acceso desde otro mundo.
Después probar la misma operación tras perder la respuesta de COMMIT y rechazar un dueño
anterior. Cerrar solo con evidencias de las pruebas de carga, aislamiento entre mundos,
migración, pérdida de quórum y restauración de la propuesta, con RPO y RTO medidos.

La partición espacial requiere demostrar primero un límite del proceso. Las instancias de
contenido y las copias del mundo abierto son decisiones separadas. Este pendiente se puede
cerrar sin ellas, sin LayerId ni campos nuevos del cliente.

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
