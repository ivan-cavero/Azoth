# Everfall Client Manager · Plan de desarrollo

Propuesta del 22 de diciembre de 2026 · Windows 11 · Herramienta interna de desarrollo.
Los comandos, pantallas y objetivos de rendimiento de este documento eran propuestas al escribirlo.

**Estado:** una parte ya existe en `platform/client-manager/` (`efm`). Lo que funciona hoy lo dice su README; este plan no se actualiza por cada entrega. Lo pendiente está en `research/pending/`.

**Primera entrega útil:** abrir el manager, pulsar **Abrir trío** y ver cómo arrancan A, B y C. Ver el consumo del equipo, de Everfall y de cada cliente. Capturar B sin cambiar de ventana. Dejar que la IA observe la prueba, abrir el código mientras corre y recibir al terminar un resumen con enlaces a las evidencias. Si C falla, conservar A y B y poder reintentar solo C.

La interfaz, los procesos reales y la CLI se construyen juntos desde el primer cliente. El entrenamiento de agentes, las ocho instancias y la sustitución completa del laboratorio antiguo quedan fuera del camino crítico.

## 1. Orden de entrega

| Prioridad | Entrega | Criterio para darla por terminada |
| --- | --- | --- |
| P0.1 | Ventana Rune, un perfil real, métricas y CLI | Ver CPU, RAM, GPU y E/S del equipo, Everfall y A. Abrir, ver estado, capturar y cerrar A desde la UI y consultar la misma ejecución desde CLI. Reabrir el manager y recuperar el historial. |
| P0.2 | Aislamiento A/B y arranque en grupo | Probar dos perfiles y después el preset de tres. Cada uno conserva configuración e identidad al reiniciar en orden inverso. Ningún log ambiguo decide el progreso. |
| P0.3 | Ejecuciones, avisos y conexión de IA | La IA inicia el trío, sigue eventos, captura B, lee cada fuente y recibe un resultado recuperable incluso tras desconectarse. Probar éxito, fallo y bloqueo. |
| P0.4 | Teclado, ratón y control manual | Demostrar acciones simultáneas distintas con el escritorio libre. Tomar B manualmente sin interrumpir A ni C. Iniciar la prueba técnica con A/B en P0.2. |
| P1 | Escenarios, comparación y varios mundos | Repetir una prueba en dos versiones, asignar A/B a un mundo y C a otro y comprobarlo en el servidor. |
| P2 | Escala, grabaciones y agentes | Medir 4, 6 y 8 cuando haya margen. Entrenar y evaluar primero seguimiento y después cooperación. |

P0.1 ya debe servir para trabajar. Si el control en segundo plano sigue abierto, publicar las capacidades verificadas de observación y mostrar qué acciones están bloqueadas. El objetivo completo de P0 exige las cuatro entregas.

## 2. Qué tenemos y por qué empezar ahora

Según [STATUS](../../STATUS.md), ya hay servidor Rust a 50 Hz, entrada al mundo y pruebas con dos clientes. En una prueba, 4,5 s de W en primer plano movieron un actor 22,9939 unidades mientras el otro permaneció quieto. Hay pruebas experimentales de cuerpos remotos estáticos. Faltan, entre otras cosas, identidad estable y validación de animación y visibilidad. Repetir el mismo ensayo desde ambos puntos de vista tiene valor inmediato.

Evidencia local: `.azoth/logs/runs/run-20261220-two-client/`, `run-20261220-two-actors-b/`, `run-20261220-124242-multiplayer/` y serie `run-20261222-render-init-21..27`.
Cliente privado observado: `1.460.6033.6024067`, SHA-256 `97F17DF315AEF97BED1303BB9D57330BE67E9E0C9E22ACB59DDE68DE837B743C`. Registrar el hash efectivo de cada ejecución.

| Punto de partida | Consecuencia para el manager |
| --- | --- |
| Launcher privado (`Start-NwPrivate.ps1`, borrado el 2026-12-24): PID y temporales por instancia, primera instancia con reglas especiales, archivos del runtime compartidos. | Sustituir la numeración especial por perfiles reservados antes de arrancar. Preparar archivos comunes una vez, sin escrituras concurrentes. |
| Automatización anterior (`private-run.py`, borrada el 2026-12-24): algunas operaciones por PID y otras dependientes del foco. El log compartido ya confundió el momento de pulsar Jugar. | Asociar toda acción y evidencia a una instancia verificada. Prohibir seleccionar la primera ventana por título. |
| El juego resuelve carpetas conocidas de Windows. Cambiar APPDATA y LOCALAPPDATA en el entorno ya falló. | Probar aislamiento real antes de declarar independientes dos perfiles. |
| Launcher público: había un prototipo visual Rust/Rune con estado simulado (`platform/launcher`, retirado; último presente en el commit `f52f29d1`). | Reutilizar estilo y componentes que funcionen. Mantener aplicaciones y ciclos de publicación separados. |
| [ADR 0010](../adr/0010-rust-authoritative-python-oracle.md): laboratorio de referencia congelado. | Todo desarrollo nuevo en Rust. Conservar temporalmente los servicios existentes necesarios para comparar resultados. |

## 3. Pantalla de trabajo

```text
Everfall   Clientes   Ejecuciones   Servidores   Perfiles       [Parar automatización]
Mundo local · 9000    Gateway listo    CPU / RAM / GPU / E/S     [Solo] [Dúo] [Abrir trío ▾]

 A · En mundo · IA          B · Menú · Manual         C · Arrancando · 12 s
 ┌───────────────────┐      ┌───────────────────┐     ┌───────────────────┐
 │   Vista de A      │      │   Vista de B      │     │ Último paso:      │
 │                   │      │                   │     │ ventana detectada │
 └───────────────────┘      └───────────────────┘     └───────────────────┘
 Capturar  Control  ⋯       Capturar  Liberar  ⋯      Diagnóstico  ⋯

 Ejecución 0042 · 2/3 en menú o más adelante       [Capturar todas] [Cancelar prueba]
 18:02:11.042  B       Menú confirmado                          [Ver captura]
 18:02:12.355  C       Esperando primer fotograma               [Ver eventos]
```

- Fondo grafito, tipografía y acentos del launcher, imágenes del juego como elemento principal. Reservar ámbar y rojo para espera anómala y error. Texto e icono para cada estado, foco visible, teclado y escalado DPI.
- Primer uso: detectar instalación privada y servicios, mostrar rutas y problemas concretos. En usos posteriores recordar el último preset. Un clic inicia el grupo; cada tarjeta aparece de inmediato, incluso durante la carga.
- Cuadrícula adaptable de una a ocho vistas. Doble clic amplía una y conserva una tira de las demás. Seleccionar una tarjeta solo inspecciona. **Tomar control** es una acción explícita.
- Cada tarjeta muestra perfil, mundo efectivo, controlador, estado, antigüedad de imagen y consumo. Menú para reiniciar, detener, abrir evidencias y ajustar resolución/calidad del próximo inicio.
- Panel inferior plegable con eventos, logs, capturas y métricas. Filtrar por cliente, servidor, gravedad e intervalo. Pulsar un evento lleva a la imagen y líneas próximas. Copiar diagnóstico saneado.
- Historial: objetivo, duración, build, resultado, última etapa por cliente y motivo del fallo. Repetir con los mismos parámetros crea otro identificador. Comparar dos ejecuciones alineadas por evento, por ejemplo entrada al mundo.
- Diseñar estados vacío, parcial, sin señal, desconectado y fallo. Validar visualmente a 100/150 % de escala, en uno y dos monitores y con ventanas tapadas.

**Presupuestos iniciales:** respuesta visual al clic en menos de 100 ms; aceptación local de la orden en menos de 500 ms con supervisor activo; captura disponible en menos de 1 s si hay fotograma reciente. Medir aparte proceso creado, primera imagen, menú y mundo. Comparar arranque en frío y caliente con el método actual. Publicar mediana y p95 con tamaño de muestra. Nunca bloquear la UI esperando al juego.

### Métricas reales desde la primera tarjeta (P0.1)

Mantener dos filas visibles sobre la cuadrícula: **Equipo** (todo Windows) y **Everfall** (procesos atribuidos a la sesión, incluidos manager y servicios locales identificados). Fijar bajo cada imagen una fila propia con CPU, RAM, GPU, VRAM y lectura/escritura por segundo. Mostrar valores y unidades incluso al ampliar una vista. En pantallas estrechas usar dos líneas. Abrir el detalle con un clic para ver tendencias de 60 s, máximos, p95 y desglose por proceso, motor y disco.

| Recurso | Equipo | Instancia y conjunto Everfall |
| --- | --- | --- |
| CPU | Uso total según tiempos de sistema de Windows. | Deltas de tiempo de kernel y usuario por proceso, divididos por tiempo transcurrido y procesadores lógicos. Escala 0–100 % del equipo. |
| RAM | Física usada/total, disponible y memoria comprometida/límite. | Memoria residente privada y bytes privados comprometidos por separado. Mostrar también conjunto de trabajo completo en detalle; evitar contar dos veces páginas compartidas. |
| GPU | Uso por adaptador y motor WDDM (3D, copia, vídeo, cómputo). Destacar el motor más ocupado. | Contadores GPU Engine por PID y adaptador. Agrupar por motor antes de elegir el más ocupado. Nunca sumar los porcentajes máximos de tarjetas distintas. |
| VRAM | Memoria dedicada usada/capacidad y compartida por adaptador. | GPU Process Memory dedicada y compartida por PID. Indicar posibles asignaciones compartidas; usar el total del adaptador para evaluar presión real. |
| E/S | Lectura y escritura físicas en MiB/s, latencia y actividad por disco, especialmente el M2 externo. | Deltas de bytes de `GetProcessIoCounters` en MiB/s por sentido. Rotular «E/S de proceso»: incluye más que disco. Para disco físico por PID validar eventos de disco ETW y permisos antes de mostrarlo. |
| Red y salud | Tráfico por interfaz, espacio libre y presión de memoria. | Tráfico por sesión cuando lo mida el servidor, latencia si existe una fuente comprobada, estado de captura y tiempo de tick por mundo. |

- Muestrear cada segundo fuera del hilo gráfico con reloj monotónico e intervalo efectivo. Vincular PID y hora de creación, incluir hijos verificados una sola vez y separar procesos compartidos. Desglosar clientes, mundos, gateway, Caddy y manager. Un servicio compartido se cuenta una vez y se identifica como tal.
- Sin primera pareja de muestras, permisos, contador o señal reciente, mostrar «N/D» con motivo y antigüedad. Distinguir cero medido, dato parcial y muestra caducada. No repartir el consumo global entre el número de clientes.
- Guardar series del equipo, conjunto y procesos con fuente, unidad, tiempo y validez. Exponer la misma muestra por `efm metrics --run r42 --json` y `efm metrics --run r42 --client B --follow --jsonl`. Asociar picos a eventos y capturas. Mostrar picos y promedios en el resumen final aunque el juego ya se haya cerrado.
- **Aceptación:** medir en reposo y con uno y tres clientes; cargar solo B, cerrarlo y reiniciarlo. Contrastar intervalos equivalentes con Monitor de rendimiento, Administrador de tareas y Monitor de recursos usando las mismas definiciones. Comprobar que la serie de B cambia, que su PID anterior deja de aportar y que UI, CLI e historial coinciden. Medir también el coste del manager con miniaturas activadas y desactivadas. Documentar diferencias y bloquear la etiqueta «validado» si no se explican.

## 4. Arquitectura y tecnologías

Ubicación propuesta: `platform/client-manager/`, workspace Rust independiente del servidor. Empezar con una sola base de código, módulos por responsabilidad y dos entradas: aplicación gráfica y `efm`. El supervisor puede ejecutarse como modo local del mismo binario y permanecer mientras haya ejecuciones activas.

| Área | Elección inicial | Validación necesaria |
| --- | --- | --- |
| UI | Rust 2024 y Rune, misma revisión fijada que el launcher | Probar primero tres vistas actualizadas, consumo y DPI. Rune está en desarrollo. |
| Integración Windows | Win32 mediante bindings Rust aprobados; handles de proceso, HWND y Job Objects donde sean compatibles | Verificar propiedad, procesos hijos y cierre limpio. Encapsular FFI y documentar invariantes. |
| Comunicación | Named pipe local con permisos del usuario, mensajes JSON versionados y límites de tamaño | Un supervisor por usuario. Rechazar conexiones remotas y órdenes fuera de la sesión autorizada. |
| Imagen | Windows Graphics Capture por ventana; evaluar miniaturas DWM para visualización | PNG bajo demanda. Medir captura tapada, minimizada, restaurada y con cambio de tamaño. |
| Datos | JSON para perfiles, manifiestos y resultados; JSONL para eventos y muestras | Escrituras atómicas de estado, lectura incremental, recuperación tras cierre abrupto. |
| Métricas | Contadores de proceso y GPU WDDM por PID; tiempos de tick del servidor si están disponibles | Validar atribución. PresentMon solo si hace falta medir presentación real. |
| IA | CLI JSON y flujo de eventos desde P0; skill `everfall-clients` al estabilizar el contrato | MCP local por stdio solo si aporta integración adicional. Reutiliza las mismas operaciones. |

Aprobar dependencias nuevas antes de incorporarlas. Sin Python nuevo, scripts de arranque obligatorios ni servicio de Windows con privilegios permanentes. Mantener la captura, disco y telemetría fuera del tick de 20 ms de `everfall-sim`.

```text
UI Rune ─────────┐
CLI efm / skill ─┼─ supervisor local ─┬─ perfiles, procesos, ventanas y control
MCP futuro ──────┘                    ├─ observación, eventos, evidencias y avisos
                                      └─ servicios locales y escenarios
```

La UI y la IA comparten el estado real. Cerrar la ventana deja las pruebas activas en segundo plano con indicación en bandeja. Salir por completo ofrece detener los procesos propios o cancelar la salida. Al reiniciar, reconciliar procesos vivos antes de aceptar órdenes.

## 5. Perfiles, arranque e independencia

Separar **perfil** persistente, **instancia** de proceso, **ejecución** de prueba y **mundo**. Una ejecución puede reutilizar clientes ya abiertos con permiso. Un reinicio cambia el identificador de instancia y anula órdenes pendientes dirigidas al proceso anterior.

1. Resolver runtime por ruta explícita, `AZOTH_PRIVATE_ROOT` y `.azoth/private-install.json`; sin ninguna de las tres, parar con un error claro. Hoy se usa `D:\Games\New World Private\runtime`. Detectar desconexión del M2 y cambios de build; detener el arranque si la ruta elegida desaparece. Steam siempre de solo lectura.
2. Comprobar cliente privado autorizado, estado de Easy Anti-Cheat, espacio, RAM, puertos y servicios. Si EAC es incierto, bloquear instrumentación y automatización. Evitar leer los 79 PAK de nuevo en cada arranque. Compartir los recursos inmutables verificados, unos 73,7 GB, y aislar las escrituras.
3. Reservar perfiles de forma exclusiva y preparar configuración, temporales y estado por instancia. Reproducir el directorio de trabajo `Bin64` y argumentos conocidos como `+lc_listWorlds`. Validar antes de crear cualquier proceso.
4. Lanzar A/B/C como lote con concurrencia limitada por mediciones. Comparar simultáneo con escalonado. Una vez segura la preparación, evitar esperar al menú de A para iniciar B. Deduplicar doble clic y reintentos de la IA.
5. Conservar handle, PID, hora de creación, ruta y HWND verificado. Revalidar si la ventana cambia. Cerrar de forma normal, esperar y ofrecer terminación forzada solo para la instancia propia confirmada. Nunca cerrar por nombre global.
6. Si una instancia falla, mantener las otras disponibles, explicar la causa y permitir reintentar la fallida. Impedir que un disco ausente o PID reutilizado redirija una orden a otro proceso.

### Prueba obligatoria de AppData

| Ruta relativa al usuario de Windows | Qué comprobar |
| --- | --- |
| `%LOCALAPPDATA%\AGS\New World` | `Game.log`, truncado, rotación, `LogBackups` y escrituras de `CrashDB`. |
| `%APPDATA%\AGS\New World` | `user_preload_settings.cfg`: resolución, ventana, calidad y monitor. Comprobar también escrituras de identidad sin copiar su contenido. |
| `savedata` bajo la ruta anterior | `DebugRenderingSystem.xml` y dos `usersettings_*.javsave` observados. Falta demostrar qué identifica el sufijo. |
| Runtime, perfil privado, temporales y registro | Identificar qué se lee al iniciar y qué se escribe al aplicar cambios, cerrar y reconectar. |

Preparar perfiles de prueba limpios, conservar intacto el habitual y registrar metadatos de accesos por proceso con herramientas autorizadas. Arrancar A, cambiar una opción inocua, salir y reabrir. Repetir con B y otra opción. Después abrir ambos, cerrar en orden inverso, reabrir B/A y finalmente añadir C. Comprobar también identidad en gateway, personaje y actor observado.

Evaluar primero usuarios locales separados con perfil cargado y acceso mínimo al runtime. Verificar escritorio, captura y confianza de certificados por usuario. Si resulta inviable, evaluar Sandboxie Plus por perfil previa aprobación. Una VM con GPU queda como contingencia para proteger el escritorio; medir compatibilidad antes de adoptarla. Ninguna opción garantiza entrada independiente. Si una fuente sigue siendo compartida, etiquetarla como tal y bloquear decisiones automáticas que requieran atribución individual.

## 6. Ver, capturar y controlar sin interferir

**Captura.** Mantener una última imagen por ventana con hora, secuencia, tamaño y estado. Empezar con 5 imágenes/s por miniatura, aumentar solo la vista ampliada y ajustar según coste. Guardar a resolución de cliente al solicitarlo. Para «Capturar todas», devolver tiempos reales y desfase máximo. Una imagen congelada se marca como antigua; si se exige una nueva, esperar con límite y devolver error. Nunca sustituir la imagen de un cliente por una captura del escritorio.

**Entrada.** Exponer pulsación, mantener con duración máxima, soltar, clic en coordenadas del contenido, desplazamiento, movimiento relativo de cámara y liberación total. Transformar coordenadas según DPI, recorte y tamaño de la imagen. Rechazar clics sobre una geometría caducada. Distinguir orden aceptada, enviada y efecto observado.

La W medida hasta ahora necesita primer plano. Los mensajes de ventana que funcionan en menús no demuestran movimiento ni cámara. Probar por separado cada capacidad en el cliente privado autorizado. Evaluar primero canales dirigidos a ventana que el juego admita. ProtoInput queda como candidato de investigación: la selección de dispositivos físicos por instancia no acredita entrada sintética para IA. Si falta un canal fiable, declarar la operación incompatible y evaluar entornos separados. Prohibir el recurso automático a `SendInput`, cambio de foco o movimiento del cursor global.

**Dispositivos físicos.** El teclado, el ratón y cada mando físico quedan reservados al usuario, también al conectar, desconectar o reconectar un mando durante una sesión. El manager no captura ni reasigna dispositivos del sistema, no envía vibración y no identifica un mando virtual solo por su índice. Antes de habilitar un modo autónomo, probar con otra aplicación en primer plano que sigue recibiendo el mando, que ningún cliente reacciona al mando físico y que las acciones automáticas no llegan a esa aplicación. Si cambia la identidad de un dispositivo virtual, detener su canal hasta verificarlo de nuevo.

**Control exclusivo por cliente.** Observadores de solo lectura simultáneos; un controlador activo entre humano, IA y escenario. Al tomar B, cancelar su cola, soltar teclas y botones, invalidar el permiso anterior y confirmar al humano. Al liberar B queda en espera hasta nueva asignación. Caducidad del permiso, desconexión, caída del controlador y parada de emergencia deben dejar la entrada neutra. Registrar únicamente acciones de juego autorizadas.

**Prueba de aceptación:** mantener otra aplicación en primer plano. A avanza, B retrocede y C permanece quieto; luego C gira la cámara y B usa un menú. Validar con capturas y movimiento observado por actor. Repetir tomando B a mano. Comprobar cero teclas o clics fuera de destino, ausencia de saltos de foco y liberación al cortar la conexión. Medir también si el propio arranque roba el foco.

## 7. CLI, IA y avisos

Ejemplo de contrato propuesto. Los identificadores son ilustrativos. La IA debe poder completar el flujo sin buscar ventanas ni rastrear carpetas por fecha.

```text
efm doctor --json
efm run start --preset trio --goal in-game --timeout 180s --json
efm run watch r42 --after 0 --jsonl
efm clients --run r42 --json
efm capture --run r42 --client B --fresh --json
efm logs --run r42 --source client:B --tail 80 --json
efm logs --run r42 --source world:local --follow --jsonl
efm run wait r42 --timeout 200s --json
efm run show r42 --json
efm run list --json
efm run cancel r42
```

El objetivo `in-game` termina al confirmar la entrada de todos. Los procesos pueden seguir abiertos. Para interactuar después, crear una ejecución de escenario sobre esas instancias verificadas:

```text
efm run start --reuse-from r42 --goal manual --json
efm control acquire --run r43 --client A --json
efm input --run r43 --client A --key W --duration 800ms --json
efm input --run r43 --client A --look-delta 120,-15 --json
efm input --run r43 --client A --click 640,410 --frame 52 --json
efm control release --run r43 --client A
efm run finish r43 --json
```

- `start` devuelve inmediatamente ID, perfiles, objetivo, plazo y ruta. Asociar el permiso de control a la sesión autenticada del solicitante. Validar identificadores, duración, coordenadas y capacidades. Sin comandos de shell arbitrarios ni lectura de rutas libres.
- `watch` entrega eventos numerados; `--after` permite recuperar los perdidos. `wait` bloquea hasta el resultado o el límite del observador. Agotar ese límite no cancela la prueba. stdout legible por máquina, diagnóstico por stderr y códigos de salida documentados.
- La skill inicia la prueba y registra una espera en segundo plano en el agente anfitrión. La finalización de esa tarea despierta a la IA con el resumen. Si el anfitrión no admite avisos, conservar el resultado consultable y mostrarlo en la aplicación. Verificar con una sesión real de IA.
- Avisar en UI y por evento de entrada, caída, falta de progreso, intervención requerida y final. Notificación de Windows opcional al estar en segundo plano. Agrupar avisos repetidos y permitir abrir directamente la evidencia.
- MCP futuro: herramientas acotadas para listar, iniciar, observar, capturar, leer, controlar y cancelar. Aplicar los mismos permisos y límites que en CLI. Tratar texto de logs, chat e imágenes como datos sin autoridad para ordenar acciones.

### Cuándo termina una ejecución

Cada preset define participantes obligatorios, objetivo, evidencia requerida, límites por etapa, plazo total y política de cierre. Distinguir proceso vivo, ventana disponible, menú confirmado y entrada al mundo. Mostrar «desconocido» si falta evidencia. La pausa por control humano queda registrada y tiene plazo explícito.

| Situación | Respuesta |
| --- | --- |
| Todos cumplen el objetivo | `succeeded`, con duración y pruebas por participante. |
| C cae o falla una condición obligatoria | `failed`, con resultados parciales de A/B y último dato válido de C. |
| Proceso vivo sin avance | Emitir `stalled`, capturar diagnóstico y avisar; si vence el plazo, `timed_out`. |
| Cancelación explícita | `cancelled`, liberar entradas y aplicar la política de cierre. |
| Supervisor interrumpido | Recuperar el diario y verificar procesos. Si no puede reconstruirse el resultado, `interrupted`. |

Persistir un único resultado terminal antes de notificar. Identificar avisos por ejecución y secuencia para deduplicarlos. Probar reconexión antes y después del evento final. Un proceso que sigue abierto tras completar el objetivo conserva su estado independiente.

## 8. Evidencias y diagnóstico

```text
.azoth/profiles/<perfil>/                 configuración persistente del manager
.azoth/sessions/<id>/
  manifest.json                           versiones, hashes, objetivo, perfiles y mundos
  timeline.jsonl                          secuencia, UTC, tiempo monotónico y origen
  actions.jsonl                           controlador, destino, solicitud y resultado
  clients/<perfil>/<instancia>/
    game.log                              solo si su origen es atribuible
    metrics.jsonl
    screenshots/
  servers/<mundo>/                        logs y métricas por proceso
  shared/                                 Caddy, gateway y fuentes ambiguas
  result.json                             veredicto, motivos y enlaces relativos
```

- Guardar versión del esquema, commit, estado de cambios locales, configuración saneada, puertos y tiempos. Correlacionar eventos por ejecución, perfil, instancia, mundo y actor cuando esté demostrado.
- Leer logs desde el inicio marcado de la prueba; reconocer rotación, truncado y bloqueo. Distinguir fuente ausente de fuente vacía. Evitar que una línea de una ejecución anterior active un clic.
- Medir CPU, memoria residente y comprometida, GPU dedicada y compartida, cadencia de captura, disco y tiempos de carga. Separar FPS del juego de frecuencia de miniaturas. Colas acotadas: descartar vistas antiguas antes que resultados.
- Excluir secretos, credenciales, tickets, claves y datos ajenos. Sanear antes de persistir o devolver texto. Capturas locales privadas y exportación revisada. Avisar de disco bajo, limitar grabación y pedir autorización antes de eliminar datos.
- Poder consultar una ejecución mientras otra sigue activa y trabajar en análisis estático contra el hash correspondiente sin sustituir el ejecutable en uso. Importar inicialmente solo referencias de lectura a `.azoth/logs/runs/`.

## 9. Servicios, Caddy y varios mundos

```text
Clientes A/B/C ─ HTTPS :443 ─ Caddy local ─ gateway 127.0.0.1:8080
       A y B   ─ UDP/DTLS ───────────────── mundo alfa :9000
       C       ─ UDP/DTLS ───────────────── mundo beta :9001
```

1. **P0:** conectar al stack existente y mostrar salud real. Verificar resolución local de los 34 nombres actuales, escucha IPv4/IPv6, confianza TLS desde el perfil, respuesta del gateway y disponibilidad del mundo seleccionado. Distinguir servicio externo de servicio iniciado por el manager. Detectar si el mundo de referencia ya ocupa 9000.
2. **P0:** ofrecer preset local para iniciar servicios faltantes en orden de dependencias, comprobar disponibilidad antes del juego y registrar fallos de arranque. Cerrar solo recursos propios sin usuarios activos. No cambiar `hosts`, instalar certificados ni rotar claves en silencio.
3. **P1:** iniciar varios `everfall-worldd` de loopback, cada uno con puerto, directorio de trabajo, datos y logs propios. El puerto se elige por argumento, `EVERFALL_NET_PORT` o 9000. Caddy termina HTTPS; DTLS del mundo se valida por separado.
4. **P1:** los cinco mundos de `server/crates/everfall-gateway/data/worlds.json` apuntan hoy a 9000. La cola selecciona por región y `AZOTH_REP_ADDRESS` es global. Diseñar asignación explícita por sesión antes de responder a la cola. Verificar persona, personaje, destino y actor tras reconexión. No depender del orden de llegada ni asumir que el cliente envía `X-Azoth-Instance`.
5. **Migración:** documentar contratos en [fichas](../../research/atlas/ontology/concepts/) antes de codificarlos. Migrar a Rust descubrimiento, identidad, selección y cola por etapas con comparación contra la referencia. Retirar dependencias antiguas solo al demostrar equivalencia, incluidas rutas de fallo. Mantener el cliente original como prueba de aceptación independiente.

Validar que A y B se observan en alfa, C queda aislado en beta y reiniciar beta deja alfa operativo. Rechazar identidad duplicada o asignación ambigua antes de automatizar acciones.

## 10. Cómo medir si acelera el desarrollo

Registrar primero una línea base del flujo actual. Repetir en el mismo equipo, build y estado de caché. Comparar tiempo humano, cambios de foco, tiempo hasta evidencia útil y porcentaje de pruebas con diagnóstico completo.

| Ensayo | Evidencia mínima |
| --- | --- |
| Inicio de trío, diez repeticiones | Un gesto por grupo, tiempos por fase, ausencia de duplicados y atribución correcta. |
| Caída de B, log bloqueado, disco lleno o M2 ausente | Aviso, motivo y recuperación sin cerrar procesos ajenos ni declarar éxito falso. |
| Desconectar IA, cerrar UI y reconectar | Entradas liberadas, historial accesible y un resultado final recuperable. |
| Movimiento y réplica | Capturas A/B/C alineadas, desplazamiento por actor y diferencias respecto al ensayo anterior. |
| Carga sostenida | 30 minutos por escalón, memoria, paginación, GPU, respuesta del escritorio y retrasos del tick. |

Equipo observado: Ryzen 5800X3D, 32 GB RAM y RTX 4070 Ti de 12 GB. Una muestra de un cliente dio 7.888 MiB comprometidos, 6.079 MiB residentes y 1.786 MiB de GPU dedicada. El estado del juego en esa muestra es desconocido. Medir 1 → 2 → 3 → 4 → 6 → 8. Probar calidad baja, resolución reducida y menor frecuencia de vistas. Frenar al aparecer paginación sostenida, falta de margen de GPU, degradación del escritorio o incumplimientos del tick. Ocho clientes siguen siendo una meta experimental.

## 11. De las pruebas a jugadores autónomos

Preparar desde P0 cinco datos: observación disponible, acción, controlador, tiempo y resultado. Conservar la procedencia humana, programada o de IA. La grabación de demostraciones humanas será voluntaria y limitada al juego. Separar señales visibles para el agente de información privilegiada usada para evaluar.

| Etapa futura | Trabajo | Cómo medir progreso |
| --- | --- | --- |
| Escenarios programados | Esperar condiciones, sincronizar A/B/C, ejecutar acciones, comprobar efectos y comparar sesiones. | Repetibilidad, desfase y fallos diagnosticados. |
| Seguimiento | A humano, B sigue y recupera contacto, C observa. Empezar con reglas y navegación; comparar después imitación. | Tiempo en distancia objetivo, colisiones, recuperación y ayuda humana. |
| Progresión individual | Navegación, recursos, inventario, fabricación, misiones, combate y subida de nivel. Evaluar NavMesh/A*, Utility AI y GOAP según necesidad. | Objetivos completados, coste, muertes, variedad y bloqueos. |
| Cooperación | Formar grupos, escoger roles, asistir a compañeros, jefes y expediciones. | Éxito colectivo, coordinación, abandonos y recuperación. |
| PvP y población | Equipos 20 contra 20, guerras, facciones, comercio, relaciones y objetivos persistentes. | Equilibrio, diversidad, impacto económico y coste por jugador. |

Compartir acciones y observaciones de juego entre tres entornos: cliente gráfico para validar percepción e interacción, cliente Rust sin gráficos para escala cuando se conozca el protocolo y simulación aislada para entrenar más rápido cuando las reglas sean reproducibles. Medir transferencia al cliente real con escenarios reservados. Reproducir acciones por sí solo no garantiza el mismo resultado.

Antes de aprendizaje por refuerzo o multiagente, establecer una referencia con scripts y demostraciones. Evaluar Burn o Candle solo al existir una tarea medible. Reservar modelos de lenguaje para conversación o planificación de baja frecuencia. Mantener servidor autoritativo, mismas reglas de recursos y combate, percepción limitada y personajes autónomos identificables.

## 12. Primera sesión de implementación

1. Revisar los componentes reales de Rune y medir el flujo actual de abrir A y obtener una captura.
2. Construir la pantalla de Clientes con una tarjeta conectada al supervisor, selector de perfil y diagnóstico de instalación.
3. Abrir A con el runtime privado, identificar su ventana, mostrar las tres filas de métricas y una imagen reciente y guardar una captura desde UI y CLI.
4. Cerrar A desde el manager, recuperar el resultado desde CLI y demostrar que una ventana ajena permanece intacta.
5. Guardar tiempos y evidencia. Pasar a A/B con la prueba de AppData y el primer ensayo de entrada independiente.

No empezar por un editor de escenarios, entrenamiento, un rediseño del launcher público ni una migración global del gateway. La primera demostración termina con una captura real y una ejecución que la IA puede consultar.
