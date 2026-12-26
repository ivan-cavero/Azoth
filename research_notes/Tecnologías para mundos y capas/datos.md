# Datos y alta disponibilidad por mundo

Evaluación independiente · 26 de diciembre de 2026. Enlaces consultados en esa fecha.
Versiones de referencia para ensayar; verificar parche, compatibilidad y plazo de soporte
antes de desplegar. La publicación reciente acredita mantenimiento, sin garantizar SLA.
Sin instalaciones, presupuestos de proveedor ni mediciones propias.

## Camino elegido

1. Desarrollo: PostgreSQL 18.7 local, una base de prueba y pool limitado del proceso.
   Soporte de la rama hasta 14-11-2030, licencia PostgreSQL. Mantener el modo local actual
   durante la transición. [1](https://www.postgresql.org/support/versioning/) · [2](https://www.postgresql.org/about/licence/)
2. Primer despliegue persistente de producción: un mundo por clúster PostgreSQL en tres
   dominios, Patroni y etcd, pgBackRest, sin caché externa. Condición de apertura: guardia
   capaz de restaurar, aislar y promover en ensayo. Si falta, limitar a pruebas sin SLA.
3. Varios mundos: separar bases y presupuestos de conexiones por mundo, aislar físicamente
   economías de carga alta. Directorio global de cuenta y ruta; pertenencia y baja validadas
   en la base del mundo. Aprovisionar por operación idempotente y publicar la ruta solo al
   confirmar; conciliar altas pendientes. No permitir transacciones económicas entre mundos.
   Zonas y layers comparten la economía y transfieren autoridad por epoch en esa base.
   Añadir procesos de simulación antes de repartir una economía entre bases.

## Comparación

- **PostgreSQL**: restricciones, bloqueo por fila y una transacción para saldo, inventario,
  perfil y asiento. El escritor único limita WAL, CPU e IOPS; una cuenta disputada serializa
  operaciones. Medir esperas antes de particionar. El quórum añade latencia de red y aplicación.
  [3](https://www.postgresql.org/docs/18/warm-standby.html)
- **CockroachDB 26.4.3**: SQL distribuido serializable, reintentos ante contención.
  Reconsiderar si un mundo rebasa un escritor aun separando mundos. Réplicas, consenso y
  rebalanceo cuestan red y disco; probar compatibilidad SQL. CockroachDB Software License,
  revisar elegibilidad Enterprise Free y coste comercial antes de elegir. [55](https://www.cockroachlabs.com/docs/releases/v26.4) · [5](https://www.cockroachlabs.com/docs/releases/release-support-policy) · [6](https://www.cockroachlabs.com/docs/stable/licensing-faqs) · [7](https://www.cockroachlabs.com/docs/stable/transactions)
- **YugabyteDB 2025.2 LTS**, parche observado 2025.2.9.1: YSQL y transacciones distribuidas;
  opción si hace falta repartir tablas de un mundo. Medir coordinación entre tabletas,
  compactación, fallos y diferencias con PostgreSQL. Núcleo Apache 2.0; revisar por separado
  gestión Anywhere. [8](https://docs.yugabyte.com/stable/releases/) · [57](https://docs.yugabyte.com/stable/releases/ybdb-releases/v2025.2/) · [36](https://docs.yugabyte.com/stable/explore/transactions/) · [42](https://raw.githubusercontent.com/yugabyte/yugabyte-db/master/LICENSE.md)
- **ScyllaDB 2026.4**: considerarla para proyecciones de perfiles reconstruibles por clave
  si SQL demuestra un cuello de lectura. LWT usa Paxos; una condición sobre una partición
  no cubre por sí sola el intercambio entre dos inventarios y el libro contable. Modelado
  por consulta, reparaciones, compactación y otra guardia. Tras OSS 6.2 AGPL cambió a
  código disponible con condiciones comerciales. Confirmar contrato y clasificación de rama:
  el fabricante cubre las dos últimas LTS y dos STS. [45](https://docs.scylladb.com/manual/stable/) · [35](https://www.scylladb.com/product/release-notes/) · [23](https://www.scylladb.com/2024/12/18/why-were-moving-to-a-source-available-license/) · [34](https://docs.scylladb.com/manual/stable/features/lwt.html)

Adopción independiente: encuesta Stack Overflow 2025, todos los encuestados de la pregunta:
PostgreSQL 55,6 %, Redis 28 %, Valkey 2,4 %, CockroachDB 1 %. Discord explica su uso de
ScyllaDB para mensajes, carga distinta de una economía. No verifiqué señal independiente
comparable para YugabyteDB. Estas señales no predicen capacidad ni cuota de mercado.
[22](https://survey.stackoverflow.co/2025/technology/) · [24](https://discord.com/blog/how-discord-stores-trillions-of-messages)

## Caché

Empezar sin ella: estado activo en zona y lecturas decisivas del líder. Si presencia o
consultas reconstruibles saturan SQL, comparar con **Valkey 9.2.2** (BSD-3-Clause, soporte
activo hasta noviembre de 2029 y seguridad hasta noviembre de 2031). **Redis 8.12.2**
recibió correcciones de seguridad en diciembre; elegir y revisar AGPLv3, RSALv2 o SSPLv1.
Preferir Valkey por licencia si los clientes y comandos usados pasan interoperabilidad.
[15](https://valkey.io/download/) · [28](https://valkey.io/topics/releases/) · [29](https://github.com/valkey-io/valkey) · [44](https://github.com/redis/redis/releases) · [14](https://redis.io/legal/licenses/) · [52](https://endoflife.date/redis)

Sentinel: un primario, dos réplicas y tres centinelas separados, quórum dos y mayoría
para elección. Cluster solo al agotar memoria o caudal de un primario: tres primarios y
una réplica por cada uno en dominios distintos de su primario; mayoría de primarios y
réplica elegible por partición afectada. Medir redirecciones, redistribución y restricciones
multiclave por slot. En ambos, réplica asíncrona y posibles pérdidas incluso con acuse.
Ante corte, omitir caché, limitar recargas concurrentes, caducar por versión y recalentar
gradualmente. Sin saldos, leases ni autorización cacheada. [12](https://redis.io/docs/latest/operate/oss_and_stack/management/sentinel/) · [13](https://redis.io/docs/latest/operate/oss_and_stack/reference/cluster-spec/) · [54](https://valkey.io/topics/sentinel/) · [16](https://valkey.io/topics/cluster-spec/)

## Operación

- Amazon RDS Multi-AZ DB Cluster reduce tareas de parcheo y promoción, cobra tres instancias,
  almacenamiento y tráfico. Documenta acuse de un lector sin exigir aplicación completa;
  no asumir equivalencia con remote_apply. Reabrir la decisión si el proveedor demuestra
  el contrato ante partición y restauración en pruebas. [21](https://docs.aws.amazon.com/AmazonRDS/latest/UserGuide/multi-az-db-clusters-concepts.html)
- Patroni 5.0.0 (MIT) y etcd 3.6.18 (Apache 2.0, rama con parches publicados) permiten
  ensayar control explícito. Tres PostgreSQL y tres votantes etcd repartidos; contabilizar
  discos, latencia entre dominios, monitorización, actualizaciones y guardias. Validar
  conjuntamente modo quorum, synchronous_mode_strict y synchronous_node_count=1,
  watchdog obligatorio y aislamiento externo. Perder mayoría impide promoción; demostrar
  intersección con el último quórum de datos. Una cancelación durante espera síncrona puede
  dejar cambios visibles localmente. Resolver con la barrera de la propuesta.
  [17](https://patroni.readthedocs.io/en/latest/replication_modes.html) · [49](https://patroni.readthedocs.io/en/latest/watchdog.html) · [18](https://etcd.io/docs/v3.6/faq/) · [40](https://etcd.io/docs/v3.6/op-guide/versioning/) · [50](https://github.com/etcd-io/etcd/releases) · [51](https://github.com/patroni/patroni/releases) · [30](https://github.com/patroni/patroni) · [31](https://github.com/etcd-io/etcd)
- Pool: repartir conexiones máximas del líder menos reserva operativa entre procesos, con
  límites por mundo, espera y tiempo de consulta. Si proliferan procesos, PgBouncer 1.26.2
  (ISC) en modo transacción y ruta redundante al líder. Probar sentencias preparadas,
  evitar estado de sesión, vaciar conexiones al promover. [39](https://www.pgbouncer.org/) · [41](https://raw.githubusercontent.com/pgbouncer/pgbouncer/master/COPYRIGHT) · [19](https://www.pgbouncer.org/features.html)
- pgBackRest 2.60.2 (MIT): copia completa y diferencial, archivo continuo de WAL, repositorio
  externo inmutable y restauración aislada. Medir bytes diarios, transferencia y descarga,
  tiempo de reproducción y conciliación. Separar permisos de borrado y ensayar pérdida de
  región con claves recuperables. [20](https://pgbackrest.org/) · [33](https://github.com/pgbackrest/pgbackrest) · [60](https://pgbackrest.org/user-guide.html) · [4](https://www.postgresql.org/docs/18/continuous-archiving.html)

## Pruebas que deciden

Seguir [la propuesta y sus objetivos](../../research/docs/persistence.md). Comparar por
mundo, máquina, proceso, zona y layer: misma carga, hardware y duración, con y sin pool
externo o caché. Incluir comercio contendido, 10.000 móviles (≈667 muestras/s teóricas
a 15 s), cierre masivo y un mundo saturado junto a otro sano. Medir coste mensual por
mundo y por usuario concurrente, incluyendo horas de guardia. Exigir cero duplicados,
rechazo de escritores antiguos, tick p99 ≤20 ms, congelación dentro del límite, lectura
vigente tras promoción y recuperación cronometrada desde copia. Publicar fallos además de
éxitos; ninguna cifra de rendimiento queda validada por esta revisión.
