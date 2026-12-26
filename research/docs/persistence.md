# Persistencia: diseño propuesto para 10.000 usuarios concurrentes

Fecha: 2026-12-26. Estado: **propuesta**, sin implementar. Todo número marcado como
**objetivo propuesto** sigue sin medirse; los únicos datos medidos que se citan proceden del
[run del gateway](../runs/run-20261226-gateway-character-store.md), citados abajo.
Nada de este documento cambia aún el servidor ni crea infraestructura.

## 1. Estado actual (medido)

- El gateway (`server/crates/everfall-gateway`) guarda personajes en un archivo JSON
  local `<discovery_dir>/character-store.json`: lista `characters` con registros
  `CharacterMetadata` e ids en `deleted`. Crear, listar (`getlogininfo`) y borrar
  personajes funciona en pruebas automáticas y sobrevive a un reinicio del gateway.
  Medido: `cargo test -p everfall-gateway` con 42 pruebas correctas, clippy y fmt
  limpios; sin prueba con cliente vivo. El run no arrancó cliente ni servicio.
- `everfall-worldd` todavía reproduce la línea base capturada de nivel 65 y **no lee
  el almacén de personajes**. Las posiciones, inventario y objetivos viven solo en
  memoria. No hay base de datos, esquema, migraciones, respaldos ni réplica.
- Un solo archivo JSON no sirve para varios procesos ni para 10.000 jugadores: no
  tiene transacciones, escritura concurrente segura, versiones, fencing ni
  idempotencia. El actor de red debe tratarse como reutilizable y carece de identidad
  de personaje estable.
- No hay mediciones de carga, latencia de guardado, fallos ni recuperación. Cualquier
  RPO, RTO o capacidad de este documento es un objetivo propuesto, no un resultado.

## 2. Contrato propuesto

[Evaluación tecnológica](../../reports/Tecnologías%20para%20mundos%20y%20capas.md) ·
[Trabajo pendiente](../pending/persistence-architecture.md). Se mantiene la separación de
[responsabilidades](../../docs/ARCHITECTURE.md). **Un mundo por proceso de simulación.** La identidad estable es
(world_id, character_id); comprobar ambos en rutas, autorizaciones y operaciones. En el modelo
lógico de abajo, cada clave de personaje y sus referencias se entienden dentro de su mundo.
Los nombres describen invariantes internos. El esquema físico queda abierto. No se requiere
LayerId, campos nuevos del cliente ni una topología concreta del juego original.

| Responsable | Relaciones, claves y restricciones |
| --- | --- |
| Gateway | accounts → personas → characters(world_id + character_id UUID como clave, persona_id FK, nombre normalizado, FTUE, deleted_at). Conservar UUID y bajas al importar JSON; bloquear conflictos. |
| Proceso del mundo | leases(character_id PK, propietario, epoch, vencimiento). |
| Proceso del mundo | state(character_id PK, versión, posición, orientación, instante de muestra), objectives(personaje, objetivo), items(instance_id PK, propietario, hueco único, cantidad positiva), balances(cuenta, moneda, saldo no negativo). |
| Almacenamiento común | operations(operation_id PK, huella de intención, resultado), ledger(operación, participante, versión, delta), outbox(event_id PK, operación, evento). Unicidad por participante y versión para el asiento agregado. |

El gateway acredita cuenta, persona, personaje y mundo mediante autorización breve de un uso.
El mundo la verifica y contrasta pertenencia y baja en el primario al tomar la sesión.
Un actor reciclable solo referencia esa sesión en memoria. Rechazar doble entrada activa;
al recuperar una sesión caducada incrementar epoch bajo bloqueo y recargar antes de simular.
El borrado requiere retirar primero la sesión y conservar historial. La creación inicializa
versión y epoch. Cada agregado, incluidos los del gateway, tiene versión y epoch de propiedad.

### Escritura y confirmación

1. Asignar una clave durable por intención de negocio, independiente de conexión, epoch y
   reintentos (p. ej., intercambio y fase). Conservarla y la huella canónica; rechazar otra
   intención con esa clave. Mantener la deduplicación mientras pueda repetirse el efecto.
2. En PostgreSQL, bloquear en orden estable las cabeceras y leases de **todos** los afectados.
   Revalidar propietario, epoch, vigencia según reloj de base y versión esperada en cada
   escritura, incluidas renovaciones, lotes y cierre. Aplicar cambios dependientes
   solo dentro de esa transacción protegida; revocar DML directo a procesos. Cero filas:
   abortar todo, descartar al dueño obsoleto o recargar y revalidar. Serializar por personaje.
3. En una transacción registrar clave única, resultado, nueva versión, estado, asientos y
   eventos. Débito y crédito equilibrados por moneda, fuentes y sumideros explícitos; cada
   objeto tiene un dueño. Mantener juntos los participantes de una economía en la misma base.
   Reintentar conflictos de serialización con límite y espera aleatoria. Consumidores deduplican
   por evento. Publicar y hacer utilizable el efecto solo tras confirmación síncrona.
4. Si se corta COMMIT, inmovilizar los afectados. Consultar la operación en el líder válido.
   Si falta, repetir con la misma clave y condiciones; la restricción única arbitra incluso
   contra una transacción aún en curso. Si existe, comprobar huella y devolver el resultado
   **solo tras una barrera durable**: confirmar una nueva escritura WAL síncrona posterior
   en la misma línea temporal vigente, revalidando propiedad. Tras cambio de líder releer.
   Una fila local puede verse durante la espera de réplica o tras cancelarla. Aplicar la misma
   barrera antes de consumir eventos o cargar estados dudosos. Sin prueba, mantener pendiente.

## 3. Tick, caída de PostgreSQL y salida

Cada 20 ms el tick procesa un número limitado de respuestas y encola sin esperar E/S.
Trabajadores con conexiones y concurrencia limitadas procesan una operación por personaje
en vuelo. Reservar capacidad antes de aceptar inventario, equipo, progreso, economía,
teletransporte, alta, baja o cierre. Son críticos: bloquear la acción dependiente
hasta confirmar; nunca fusionar ni descartar. Sin capacidad o base, rechazar nuevas acciones
críticas y entradas; resolver las pendientes por clave, incluso tras caída del proceso.

Posición ordinaria: repartir vencimientos; 10.000 móviles / 15 s ≈ **667 muestras/s**
de media teórica, aparte de críticos y ráfagas. Fusionar solo posiciones sucesivas del
mismo dueño sin atravesar una operación crítica. Adelantar el envío según latencia medida.
Una posición pendiente por personaje; limitar también bytes totales, solicitudes críticas
y edad. Fijar topes por proceso en la prueba de memoria antes de admitir carga. Al 80 %
reducir admisión; si falta espacio congelar al afectado antes de aceptar más cambios.

**Límite duro: 15 s de movimiento sin respaldo.** Antes de cada avance comparar con el
instante de simulación de la última muestra confirmada, nunca con la llegada del ACK.
Congelar antes de rebasar el límite o perder la certeza de lease, lo que ocurra primero.
Mantener red y tick de otros jugadores. Si la interrupción persiste, desconectar sin
declarar guardado, con reintentos limitados y cortacircuitos. Recuperar por lotes tras
verificar líder, lease, versiones y operaciones dudosas; descartar colas de epochs vencidos.
La RAM se pierde en una caída. El límite mide movimiento aceptado, no duración del corte.

Logout: detener entradas, resolver críticos y guardar posición final, cierre y revocación
con incremento de epoch atómicos. Solo entonces confirmar salida. Si vence el plazo, retirar
conexión sin anunciar éxito; resolver la clave o esperar caducidad y recuperar el último
estado confirmado. Aplicar el mismo cierre al agotar la gracia de una desconexión abrupta.

### Hipótesis futura: traspaso entre procesos

Solo si las mediciones justifican dividir espacialmente un mundo, ensayar este flujo.
Una celda de visibilidad local no exige traspaso. Una instancia de contenido aísla una
actividad concreta. Duplicar el mundo abierto (layers) cambiaría quién comparte el espacio;
[New World documentó hubs y shards locales](new-world-zones.md) en 2022 y 2024 respectivamente.
En 1.460 se desconocen su alcance y protocolo. Para Everfall, evaluar copias solo tras validar
el gameplay, investigar la versión y medir saturación local. Ninguna de estas opciones
condiciona el esquema inicial.

Preparar capacidad en destino sin activar actor. Congelar origen y drenar críticos.
Una transacción idempotente guarda el estado y la ruta, cambia dueño y aumenta epoch.
Antes del commit, cancelar reserva y reanudar solo si la lease original sigue vigente;
si murió el origen, recuperar desde el último guardado tras caducar. Con respuesta dudosa,
ambos esperan resolución por clave y lease. Después del commit, el origen queda excluido
aunque se pierda el aviso. El destino carga y verifica antes de activar una vez. Si muere,
reasignar con otra época al vencer, desde el snapshot. Nunca deshacer unilateralmente.

## 4. Disponibilidad y recuperación

Desarrollo: un PostgreSQL local, sin HA ni Docker obligatorio ([ADR 0009](../../docs/adr/0009-native-dev-vs-compose.md)).
Producción: primario y dos réplicas en tres dominios, Patroni con modo de quórum estricto,
un acuse remoto obligatorio (ANY 1 de dos, remote_apply), WAL durable local y remoto.
Prohibir degradación asíncrona y cambios de sesión que relajen durabilidad. Solo el
líder vigente sirve lecturas decisivas. Cortar conexiones antiguas al cambiar de líder.

etcd con tres votantes separados, mayoría 2/3. Sin mayoría cerrar admisión, detener al
líder antes del vencimiento mediante watchdog obligatorio y bloquear promoción. Para
promover, exigir mayoría, aislamiento probado del anterior (apagado externo si hace falta)
y evidencia del quórum de datos de la última configuración. Con ANY 1 y primario perdido,
comparar **ambas** réplicas en la misma historia y reproducir hasta el mayor WAL durable
comúnmente verificable que cubra todos los commits confirmados. Si falta evidencia, parar.
Restablecer réplica síncrona antes de abrir tráfico. Resincronizar o reconstruir el antiguo
primario. Un epoch de aplicación por sí solo no aísla otra copia de la base.

Redis/Valkey opcional para presencia reconstruible. Sentinel para un primario con réplicas;
Cluster reparte claves si se agota un nodo. Ambos pueden perder escrituras recientes.
Ante caída, omitir caché, limitar consultas y degradar presencia; invalidar al recuperar.
Sesiones, saldos y autoridad siempre se comprueban en PostgreSQL.

Copias completas semanales, diferenciales diarias y WAL continuo, cifrados fuera de región,
inmutables 30 días con permisos y recuperación de claves independientes. Verificar cadena
y restaurar mensualmente en aislamiento a un instante elegido; trimestralmente simular
pérdida regional. Cercar región anterior, renovar generación y sesiones, reconstruir réplicas,
comparar versiones, claves, asientos, saldos, objetos, bajas y transferencias con registros
externos disponibles. Identificar tramo perdido; aislar discrepancias, reaplicar solo
intenciones verificadas e idempotentes con autorización. No prometer recuperar WAL ausente.

| Fallo | RPO propuesto | RTO propuesto hasta servicio seguro |
| --- | --- | --- |
| Proceso del mundo | 0 críticos confirmados; ≤15 s de movimiento | ≤30 s |
| Primario o un dominio | Igual | ≤60 s |
| Sin mayoría o sin quórum de datos | Congelación; mismo límite si se conserva el historial | Sin plazo durante aislamiento; ≤60 s tras recuperar evidencia |
| Caché | 0 datos autoritativos | Sin interrupción crítica |
| Región | ≤5 min según último WAL externo verificado, más movimiento pendiente | ≤4 h incluida conciliación |
| Corrupción lógica | Hasta el último punto sano; cuantificar operaciones posteriores | ≤4 h desde elección del punto |

## 5. Despliegue y aceptación

Migrar con un ejecutor y bloqueo: ampliar esquema compatible N/N−1, rellenar por lotes con
control de versión, validar y cambiar lecturas, retirar columnas después de la ventana de
reversión. Limitar bloqueos y crear índices concurrentemente. Para importar JSON detener
altas y bajas, conservar copia, verificar UUID, recuentos y bajas antes del corte único.
Si falla antes del corte volver al archivo; después, revertir código compatible conservando SQL.

Alertar por pérdida de mayoría, réplica obligatoria o lease, WAL externo con retraso próximo
a 5 min, disco proyectado insuficiente, copia o ensayo vencido, cola al 80 %, congelación,
commit dudoso sin resolver, divergencia contable y ticks >20 ms. Registrar duración y alcance.

Validar con 100 → 500 → 1.000 → 2.500 → 5.000 → 10.000 usuarios dispersos y concentrados,
ráfagas de comercio, reconexión y cierre. Registrar por mundo, máquina y proceso
versiones, hardware, duración, CPU, RAM, red, IOPS, WAL, bloqueos, pool, cola, p50/p95/p99
de commit y tick, ticks >20 ms, edad de muestras y coste. Exigir p99 del tick ≤20 ms,
cero esperas SQL en tick, memoria acotada y cumplimiento de la tabla. Inyectar latencia,
disco lleno, corte durante COMMIT, actor reutilizado, doble sesión, dueño pausado,
pérdida de cada dominio, DCS, caché y archivo WAL. Verificar
alarmas, ningún efecto duplicado ni lectura obsoleta, restauración, migración y reversión.
Si se prototipa la partición, repetir por partición con fallos antes y después del traspaso.
Guardar resultados y tiempos reales antes de aceptar capacidad o disponibilidad.
