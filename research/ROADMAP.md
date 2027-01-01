# Everfall · mapa de objetivos

Orden acordado el 26 de diciembre de 2026. [Estado actual](../STATUS.md) ·
[Pendientes detallados](pending/) · [Pruebas](runs/) · [Sistemas](progress/systems/).

La primera casilla abierta de P0 marca el trabajo actual. P1 puede avanzar en paralelo
si no interfiere con la prueba. Para ver todos los pendientes: `tools\blood.ps1 records pending`.
Las casillas son hitos; cada ticket conserva los detalles, el estado y la evidencia.
Al cerrar uno, enlazar la prueba y actualizar este mapa y el sistema correspondiente.
Una hipótesis o una prueba simulada no cierran una comprobación visual.

## P0 · Retirar al jugador remoto sin dejar un fantasma

- [x] Reproducir con dos clientes: [cierre, +38,75 s](runs/run-20261226-live-close-rejoin.md)
  y [salida del radio, +161,25 s](runs/run-20261226-live-range-exit.md).
- [x] Separar [revocación de comunicación](atlas/ontology/concepts/msg.client-remove-entry.json)
  de [retirada de la representación](findings/2026-12-26-remote-actor-visual-removal-trigger.md).
- [x] Identificar el [control integrado y sus contadores vacíos](findings/2026-12-26-state-bundle-0x08-serialization-control.md).
- [x] Aclarar por análisis estático los [dos indicadores restantes](findings/2026-12-26-state-bundle-flags-and-piggyback-stop.md)
  y que un bundle normal puede llevar la retirada. Sus nombres oficiales siguen sin conocerse.
- [x] Documentar en el atlas las condiciones de envío y [implementar en Rust](pending/peer-close-ghost.md)
  la retirada por observador. Probar que conserva al jugador local y a terceros, y que
  no actualiza al actor retirado.
- [x] [Validar en memoria](runs/run-20261226-live-stop-removal.md), en modo lectura: visible, fuera de alcance
  y de vuelta. La entidad se elimina y, al volver, ocupa un solo hueco.
- [x] [Con dos clientes, en ambos sentidos](runs/run-20261226-live-stop-removal.md): desaparecen cuerpo y
  nombre al salir del radio y al cerrar; al volver hay un solo actor. 17 salidas y 17 regresos.
- [ ] Repetirlo con tres clientes a la vez. Hoy lo cubre solo una prueba automática.
- [ ] [Repetir reconexiones](pending/client-rejoin-crash.md) y registrar cuántas, errores y tiempos.
  Separar salida por menú, cierre gestionado, caída del proceso y corte temporal de red.
  Medir el periodo de gracia; comprobar vulnerabilidad cuando exista daño.

## P1 · Investigación e infraestructura que aceleran las pruebas

- [x] [Reutilizar resultados entre sesiones y medir llamadas](runs/run-20261226-analysis-tools.md).
- [x] [Verificar el arranque de Ghidra reutilizando el proyecto](runs/run-20261226-ghidra-serve.md).
- [ ] [Medir en frío y caliente](pending/analysis-speed-trials.md): tiempo hasta evidencia válida,
  errores, repeticiones y coste. [Automatizar escrituras seguras](pending/research-tooling.md).
- [ ] [Continuar el mapa del cliente](pending/client-map.md) por preguntas que desbloqueen trabajo.
  [Revisar registros incompletos](pending/cited-runs-without-record.md).
- [ ] [Revisar el backlog y la publicación de registros](pending/research-tooling.md):
  duplicados, bloqueos caducados y datos sensibles.
- [ ] [Aislar perfiles y logs](pending/client-profile-isolation.md), [identidades](pending/client-character.md)
  y [repetir escenarios entre versiones](pending/manager-scenarios.md) sin intervención manual.
- [ ] [Inspector por jugador](pending/manager-player-inspector.md), [mapa de entidades](pending/manager-map-server-world.md)
  y [métricas del tick](pending/tick-metrics.md). Distinguir datos desconocidos de ceros.
- [ ] [Clientes simulados](pending/simulated-clients.md): validar primero uno frente a un cliente real
  antes de multiplicar la carga.

## P2 · Sesión, movimiento y personajes

- [ ] [Evaluar la persistencia](docs/persistence.md) y [probar fallos](pending/persistence-architecture.md):
  un mundo por proceso e identidad estable del personaje dentro de su mundo. Medir guardado
  y recuperación por mundo, máquina y proceso, sin añadir campos al cliente.

- [ ] [Entrada sin bloqueos](pending/loading-stuck.md), [retorno desde menú](pending/menu-reenter-stuck.md),
  [aparición propia](pending/own-spawn.md) y [prólogo](pending/ftue-prologue-zone.md).
- [ ] [Visibilidad mutua](pending/players-see-each-other.md), [nombre](pending/remote-nameplate.md)
  y [posición con muros e inventario](pending/camera-distance.md). Revisar si sigue haciendo falta
  la [ayuda temporal de renderizado](pending/remote-render-shim-launch.md).
- [x] [Cambio de equipo visible entre jugadores](runs/run-20261225-change-gear.md).
- [ ] [Inventario y equipo](pending/change-worn-gear.md): límites de peso, sobrecarga, desequipar,
  apariencia individual y verificación de esquivas por carga.
- [ ] [Movimiento](pending/movement-set.md) y [animaciones](pending/remote-motion-actions-gaps.md):
  natación, apuntar, disparar, recargar y magia. Aquí se valida la representación visual.
- [ ] [Sesiones de 30 min y 2 h sin sondas](pending/long-session.md) y
  [pruebas con el cliente original](pending/stock-client.md).
- [ ] [Persistencia](progress/systems/persistence.json): personaje, posición, inventario y progreso
  sobreviven a reinicio y reconexión según los límites de pérdida acordados, sin duplicados.

## P3 · Una zona con entidades, antes del combate

- [x] [Entidades del mundo](pending/world-entities.md): identidad estable, posición, aparición
  y retirada por proximidad, con dos observadores ([run](runs/run-20261231-creature-live.md)).
- [x] [Movimiento de NPC](pending/npc-movement.md) y [primera criatura de prueba](pending/zone-test-mob.md):
  quieta y después en movimiento, reproducible, con reinicio independiente del daño ([run](runs/run-20261231-creature-live.md), [finding](findings/2026-12-31-test-creature-zone.md)).
- [ ] Preparar un segundo jugador como objetivo controlado. Comparar ambos puntos de vista
  y el estado del servidor.

## P4 · Combate real, solo tras P3

- [ ] [Primer impacto](pending/server-side-hits.md): espada contra criatura quieta en su zona;
  comprobar acierto, fallo, distancia, defensa, vida y reacción en ambos clientes.
- [ ] [Criaturas](pending/mobs.md): muerte, reaparición y [botín](progress/systems/loot.json).
- [ ] [Disparos y proyectiles](pending/server-side-shots.md), [habilidades y cooldowns](pending/server-side-abilities.md),
  maná, stamina, efectos, maestrías, experiencia y [atributos](pending/attribute-spend.md).
- [ ] [PvP controlado](progress/systems/territory-war-pvp.json): repetir contra otro jugador,
  probar desconexión durante daño y definir la política de gracia con evidencia.

## P5 · Capacidad y múltiples mundos

- [ ] [Comparar despliegues](../reports/Tecnologías%20para%20mundos%20y%20capas.md): medir carga, coste y
  recuperación por mundo, máquina y proceso. Saturar un mundo y verificar el aislamiento de otro.

El objetivo son 10.000 jugadores repartidos por un mundo. Condiciona desde ahora lo que se escribe:
el trabajo por jugador depende de quién está cerca, no de cuántos hay conectados. Los límites
conocidos y las reglas están en [server-capacity](pending/server-capacity.md).

- [ ] Quitar los límites conocidos antes de subir la carga: celdas de mapa para decidir quién ve a
  quién, recepción que toque una sola conexión, estados más pequeños y menos frecuentes a distancia.
- [ ] Ver a más de 38 jugadores a la vez y elegir a quién se dibuja en una multitud.
- [ ] [Benchmarks reproducibles](pending/server-capacity.md): 100 → 500 → 1.000 → 2.500 → 5.000 →
  10.000 jugadores activos. Registrar hardware, versión, duración, CPU,
  RAM, tráfico por jugador, latencia, p95/p99 del tick y cuántos superan 20 ms.
- [ ] Comparar población dispersa, [50 jugadores en alcance mutuo](pending/remote-state-rate.md),
  concentraciones en ciudad, desplazamientos por el mapa y reconexiones.
- [ ] Solo si se mide un límite espacial en un proceso, [evaluar partición](pending/server-zones-layers.md)
  entre procesos. Repetir la carga y medir por partición el coste de fronteras y traspasos.
- [ ] Contrastar los [hubs de simulación de 2022 y shards locales de 2024](docs/new-world-zones.md)
  con la versión 1.460: alcance y protocolo desconocidos. Separar instancias de contenido
  de copias de áreas abiertas. Solo tras validar el gameplay y medir saturación local,
  evaluar un prototipo de copias y medir por copia la continuidad de grupos.

## P6 · Contenido y distribución a futuro

- [ ] [Misiones](progress/systems/objectives.json), [recolección](progress/systems/gathering.json),
  [fabricación](progress/systems/crafting.json), almacenamiento y [comercio](progress/systems/economy.json).
- [ ] [Chat y grupos](progress/systems/social-chat-voice.json), [facciones](progress/systems/factions-companies-groups.json),
  territorios, guerras, monturas, vivienda, expediciones, clima, ciclo diario y eventos.
- [ ] [Servidor en Linux](pending/linux-server.md): compilación, despliegue y equivalencia con Windows.
- [ ] [Launcher propio](pending/player-launcher.md): perfiles, actualización verificada, arranque
  y recuperación. Separado de la consola de desarrollo.
