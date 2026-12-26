# Zonas y capas distribuidas — decisión provisional, 26-12-2026

Evaluación independiente desde fuentes primarias; no había zonas.md en destino. Sin pruebas de carga ni despliegue. Los números de diseño son hipótesis para ensayar, no límites del software. No se verificó el selector de modelo/esfuerzo del entorno.

## Mínimo recomendado

Hosts Linux homogéneos, unidades systemd parametrizadas, un proceso por partición activa, gateways estables por mundo, un coordinador con directorio transaccional persistente y RPC directo multiplexado. Prometheus desde el inicio. Sin broker ni Kubernetes de partida. Para tolerar pérdida de host hace falta capacidad de reserva y almacenamiento fuera del host; sin réplica del directorio se acepta parada del control, no dos coordinadores independientes.

- Mundo = identidad y economía independientes; layer = copia de la simulación espacial, no duplicado de inventario; zona = región de esa copia. Clave de asignación (mundo, layer, zona, partición). Sesión y personaje únicos por mundo; un solo propietario mutable por entidad. Los vecinos reciben sombras de solo lectura y envían intenciones al dueño. Mantener grupos en una capa; un punto caliente indivisible no se arregla añadiendo procesos vacíos.
- El coordinador elige host por CPU de tick, memoria, salida de red, conexiones y afinidad vecinal; reserva antes de admitir. Directorio: clave, host, instancia, época creciente, vencimiento, estado y último checkpoint. Arrendamiento por reloj del almacén, renovación antes de 1/3 del plazo, parada conservadora local si no se confirma. Al cambiar dueño, compare-and-swap e incremento de época; almacenamiento y gateway rechazan escrituras y respuestas obsoletas, incluso tras reconexión. Aislar por credenciales de mundo, ACL, cuotas de admisión, CPU/memoria por unidad y colas acotadas; máquinas distintas si la confianza difiere.
- Cruce: reservar destino, copiar snapshot al tick T, mantener origen único escritor hasta barrera, enviar delta final y última secuencia, confirmar destino preparado, conmutar dueño y ruta lógica en transacción, reenviar cola numerada y deduplicar por operación. Antes del commit abortar al origen; después recuperar destino con nueva época, nunca reactivar origen por timeout. No aceptar efectos económicos dos veces: transacción persistente con idempotencia antes de confirmar.
- Recuperación: snapshot versionado + diario duradero por partición; restaurar hasta secuencia confirmada, validar continuidad antes de abrir tráfico. Si falta diario, detener y reconciliar. Pérdida de quorum: sin reasignaciones y parar al expirar. Ensayar caída antes/después del cambio y partición del antiguo dueño: cero escrituras dobles, cero operaciones confirmadas perdidas. Medir RTO incluyendo expiración, carga y replay; objetivo inicial 30 s, no garantía.

## Presupuesto reproducible

Contar sockets internos en ambos extremos para dimensionar hosts, una sola vez por enlace global. Ejemplo: 10 hosts de simulación × 8 procesos, 2 gateways separados, 10 000 sesiones (una conexión por sesión en este modelo), 1 canal por pareja gateway–proceso, máximo 4 vecinos simétricos por proceso con un canal bidireccional compartido, 1 canal al coordinador por proceso y gateway. Sin malla completa.

- Host simulador ≤ 8 × (2 + 4 + 1) = 56 extremos; gateway equilibrado 5 081, tras caída del otro 10 081; coordinador 82. Global ≤ 10 000 + 160 + 160 + 82 = 10 402 enlaces. No confundir sesiones UDP con descriptores si el listener es compartido.
- Añadir por separado pools de datos, observabilidad, listeners, ficheros, conexiones transitorias y reconexión. Con 30% libre, límite de descriptores por proceso ≥ techo((pico local + extras)/0,70); revisar también agregado del host, puertos por destino, conntrack y memoria de buffers. No abrir un pool por jugador. Comprobar bytes/s = sesiones × actualizaciones/s × bytes medios con cabeceras + réplicas y migraciones; medir ráfagas y reintentos. Exigir que tras perder el mayor host siga cabiendo la carga por recurso y por zona, no solo en promedio.

## Cuándo cambiar (umbrales propuestos)

- Tick de 20 ms: si p99 supera 14 ms durante 5 min o recurso limitante supera 70%, frenar admisión, mover particiones frías y subdividir la caliente si el tráfico de frontera lo permite. Nueva capa para grupos nuevos si la zona no se divide. Consolidar solo bajo 40% durante 30 min y con reserva de fallo. Si se agotan 20 ms, degradar trabajo no esencial, no la validación.
- systemd controla recursos [7] pero no recoloca entre máquinas. Evaluar Kubernetes al superar 10 hosts o dos intervenciones manuales semanales por recolocación; comparar coste operativo y recuperación en fallo real. Agones asigna atómicamente GameServers [2], útil con reservas calientes y rotación de instancias; no transfiere estado ni garantiza exclusión por entidad. Adoptarlo solo si arrancar bajo demanda incumple el tiempo de entrada y una flota preparada lo corrige. No reiniciar zonas persistentes como partidas descartables.
- RPC directo para tick y cruces, con deadlines, presión inversa y secuencias. Al tercer consumidor independiente de avisos efímeros evaluar Core NATS (como máximo una entrega [4]); perder un aviso obliga a releer directorio. JetStream para consumidores desconectados que necesiten replay [3]: outbox transaccional, acuse tras aplicar, deduplicación y límite de retención. Kafka para histórico particionado con orden por clave [16], no reloj global: justificar si varios grupos requieren días de replay y la prueba a 2× pico con JetStream incumple recuperación o coste. No operar ambos sin necesidad demostrada. Ningún bus arbitra autoridad.
- Prometheus: histogramas de tick, espera, cruce y restauración; contadores de rechazos por época, pérdida de lease y reintentos; gauges de colas, sockets y saturación. Etiquetas acotadas por rol/mundo y zona estable, no jugador ni instancia efímera [8]. Añadir trazas OpenTelemetry y Collector [9] cuando no se localice la demora entre servicios: muestrear 1% y priorizar errores, exportar fuera del tick. Complementa, no sustituye, el almacenamiento de métricas.

## Vigencia, licencia y adopción

Snapshot de publicaciones oficiales; las fechas no prueban compatibilidad mutua ni soporte de una distribución. Enlaces de versión y licencia del upstream, no de servicios gestionados. systemd declara excepciones por archivo; prevalece README sobre clasificación automática de GitHub.

|Proyecto|Publicación observada|Licencia|Uso documentado|
|---|---|---|---|
|systemd/systemd|[v263](https://github.com/systemd/systemd/releases/tag/v263) 2026-12-17|LGPL-2.1-or-later con excepciones [0]|Debian desde Jessie [20]|
|kubernetes/kubernetes|[v1.38.0](https://github.com/kubernetes/kubernetes/releases/tag/v1.38.0) 2026-12-16|[Apache-2.0](https://github.com/kubernetes/kubernetes/blob/HEAD/LICENSE)|Supersolid, GKE [18]|
|googleforgames/agones|[v1.63.0](https://github.com/googleforgames/agones/releases/tag/v1.63.0) 2026-12-17|[Apache-2.0](https://github.com/googleforgames/agones/blob/HEAD/LICENSE)|Snake Rivals, Supersolid [18]|
|nats-io/nats-server|[v2.15.4](https://github.com/nats-io/nats-server/releases/tag/v2.15.4) 2026-12-15|[Apache-2.0](https://github.com/nats-io/nats-server/blob/HEAD/LICENSE)|Form3, pagos multicloud con JetStream [17]|
|apache/kafka|[4.4.0](https://kafka.apache.org/community/downloads/) 2026-10-22|[Apache-2.0](https://github.com/apache/kafka/blob/HEAD/LICENSE)|LinkedIn, operación histórica a escala [12]|
|prometheus/prometheus|[v3.17.0](https://github.com/prometheus/prometheus/releases/tag/v3.17.0) 2026-12-11|[Apache-2.0](https://github.com/prometheus/prometheus/blob/HEAD/LICENSE)|SoundCloud desde 2013 [13]|
|open-telemetry/opentelemetry-collector|[v0.167.0](https://github.com/open-telemetry/opentelemetry-collector/releases/tag/v0.167.0) 2026-12-09|[Apache-2.0](https://github.com/open-telemetry/opentelemetry-collector/blob/HEAD/LICENSE)|Akbank, Collector en infraestructura propia [14]|

Los casos de Google Cloud y Synadia son testimonios publicados por proveedores. Los históricos prueban uso, no versión actual. Ninguno mide este mundo persistente. Falta validar en carga desigual, reconexión simultánea, recuperación del diario y partición de red; no se dimensionó hardware real.

### Fuentes consultadas
- [0] https://raw.githubusercontent.com/systemd/systemd/main/README
- [2] https://agones.dev/site/docs/reference/gameserverallocation/
- [3] https://docs.nats.io/nats-concepts/jetstream
- [4] https://docs.nats.io/nats-concepts/core-nats
- [7] https://www.freedesktop.org/software/systemd/man/latest/systemd.resource-control.html
- [8] https://prometheus.io/docs/practices/naming/
- [9] https://opentelemetry.io/docs/collector/
- [12] https://engineering.linkedin.com/kafka/running-kafka-scale
- [13] https://prometheus.io/blog/2016/01/26/one-year-of-open-prometheus-development/
- [14] https://opentelemetry.io/docs/guidance/reference-implementations/akbank
- [16] https://kafka.apache.org/41/getting-started/introduction/
- [17] https://www.synadia.com/blog/how-form3-built-a-multi-cloud-low-latency-payments-service-with-nats-io-jetstream
- [18] https://cloud.google.com/customers/supersolid
- [20] https://wiki.debian.org/Init
