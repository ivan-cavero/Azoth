# Carrier inbound: why the client never consumes our ladder

Feature: find the ENTIRE inbound flow of the private client from the DTLS/Carrier
datagram to the message dispatch, name every step, understand what each step waits for,
and locate why the client **never consumes our ladder records** (`0x65c` self-ident in
particular) against the Rust server while it does against the Python lab. Then fix it and
document it.

Client build: 1.460.6033.6024067, SHA-256 `30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033`.

## Specs

- **S1** — the mandate, verbatim: "algo estamos enviando mal entonces no? algo no emos
  medido bien o algo no hemos entendido, haz clas cadenas de proebs en vivo que necesites,
  quiero que averigues todo el lfujo que pasa entenderlo dale nombre entender que espera y
  demas no pares hasta sacar que es y como arreglarlo y documentarlo dalre nombre, etc"
- **S2** — naming: every step of the flow gets a name and a one-line "what it waits for".
- **S3** — the fix must make the private 1.460 client consume our ladder against
  `everfall-netd` (rung 15 `WaitingForActorGameConnection` -> `WaitingForSpawnPoint`).
- **S4** — document the flow and the fix (feature doc + `research/atlas/meanings.md` row).

## Tasks

| ID | Spec | What | Route | Evidence |
| --- | --- | --- | --- | --- |
| F1 | S1 | Capture the real enqueue PC (the parse step that pushes a record). | probe | pending |
| F2 | S2 | Decompile the enqueue/parse chain; name each step and its wait. | inline | pending |
| F3 | S1 | Compare the Rust vs Python inbound at each named step (counters). | probe | pending |
| F4 | S3 | Name the send defect in `everfall-netd` and fix it. | worker | pending |
| F5 | S3 | Live re-run: rung 15 crosses against the Rust server. | live | pending |
| F6 | S4 | Document: feature doc + `meanings.md`. | inline | pending |

## Log

- **L1** — user's mandate, verbatim: see S1 above.
- **L2** — starting boundary (from `odd/tasks/1.460-frontier.md` L31-L40): against the Rust
  server the client reaches `WaitingForActorGameConnection` and times out; the `0x65c`
  handler never runs (0 vs 1); the dispatch fallback `FUN_14647c210` never runs (0 vs 1);
  the queue drainer `FUN_146b6e7c0` runs a lot (drains=1678), so inbound records DO flow —
  our `0x65c` record is specifically not dispatched. The byte corpus says our ladder body
  is identical to the reference, so the defect is in the surrounding context (framing,
  channel, sequence, or an unanswered handshake), not the body bytes.

- **L3** — F1 + chequeo decisivo (run v3, `.azoth/logs/run-20261104-enqueue-rust3/`).
  - El watchpoint de encolado (filtro corregido) disparó **una vez** contra nuestro servidor: `pc_rva=0x644b330` (`FUN_14644b330`), con `drains=3423`. Pero esa función resultó ser un **state machine por fases** (`switch(*(int*)(param_1+0x1530))`), no el encolado → el watchpoint sobre el contador de la cola es ruidoso (captura stores a direcciones que coinciden).
  - **El servidor SÍ manda la escalera completa**: `ladder sent` = 17 B (keepalive `SM_CLOCK_SYNC`), 25 B (heartbeat `0x15d`), 89 B ×2 (`0x40a`, `0x1be`), ~12 × 1114 B + 622 B = el **`0x65c` (12.702 B) troceado a 1.100**, 123 B (`0x663`), y el state bundle `0x08` en 1114 B. **No hay truncamiento de envío.**
  - **Flujo nombrado (S2)** hasta ahora: (1) *DTLS transport* (`everfall-net`); (2) *Carrier envelope/records* (server↔client); (3) [cliente] *record decoder* → (4) *message queue* (drenador `FUN_146b6e7c0`; la cola está en `processor+0x50`, contador 64-bit en `queue+0x30`); (5) *dispatch* (tabla hash; fallback `FUN_14647c210`); (6) *handler* `0x65c` = `FUN_146455ec0`; (7) *setter* `FUN_145a88140` → `[carrier+0xA0]=2`.
  - **Frontera abierta**: por qué el record `0x65c` —que el servidor manda y el cliente ACKea a nivel transport— no llega a la cola/dispatch contra el Rust. Siguiente: hookear el *record decoder* (paso 3) para etiquetar el `0x65c` en el parse.

- **L4** — dos hallazgos que reencuadran el problema.
  - **(a) El lab NO manda self-ident post-V3.** `services/world/src/azoth_world/rep.py:66` → `POST_V3_ENABLED = False`; `maybe_send_post_v3` (línea 4950) sólo emite si está activo. El `0x65c` del lab llega por el **replay de la captura**: `.azoth/logs/world.log` muestra `"event": "replay", "seq": 6, "type": "0x65c", "size": 12706, "chunks": 12, "remaining": 101` — o sea el `0x65c` es el **mensaje seq 6 de una secuencia de ~107 capturados**, con el `sequence` del propio capture. Nuestro `everfall-netd` manda el `0x65c` como **4º record de una escalera propia de 22**, con contador propio (`post_v3_message_seq` desde 1).
  - **(b) El framing chunked YA es paritario** y no es la diferencia: referencia `chunk_replay_payload` (`javelin/wire.py:68-87`) corta a 1100 B con countdown, pero `_send_replay_message` (`rep.py:4744`) usa **total** por defecto (`REPLAY_CHUNK_COUNT_TOTAL`), flags `0x25`, **un chunk por datagrama**, gap 4 ms y seq que incrementa por chunk. Nuestro Rust (`ladder.rs:443/472`, `rep.rs:747/773`) hace exactamente lo mismo, y `oracle_differential` lo fija.
  - **Flujo nombrado completo (S2)** — pasos y qué espera cada uno:
    1. *DTLS transport* (`everfall-net`): handshake; entrega bytes.
    2. *Carrier envelope/records*: `[0x80 0x01][seq][records]`; records con canal/flags/seq.
    3. *Record decoder* (cliente; candidato 1.460 `0x146b6ea20`, vecino del drenador `0x146b6e7c0`): lee el **vlq32 de longitud**, deserializa, y **si el unmarshal falla no encola** (loguea por `FUN_146b6c500`).
    4. *Ten-GUID switch*: diez tipos conocidos se manejan inline; **todo lo demás** va al push de la cola (`0x65c` no está entre los diez → debe encolarse).
    5. *Message queue* (`processor+0x50`, contador en `queue+0x30`): encolada por `FUN_146b6bf50` (1.400) — pendiente de VA 1.460.
    6. *Drainer* `FUN_146b6e7c0`: saca items, resuelve handler por tabla hash; miss → fallback `FUN_14647c210`.
    7. *Handler* `0x65c` = `FUN_146455ec0` → *setter* `FUN_145a88140` → `[carrier+0xA0]=2`.
  - **Hipótesis rankeadas para el próximo run** (H2 es la más fuerte):
    - **H2 (contexto/orden)**: el lab reproduce la secuencia capturada completa (~107 mensajes en orden de capture, con sus `sequence`); nosotros mandamos 22 records sintetizados. Algún mensaje previo (registro de actor/PlayerManager) puede ser necesario para que el `0x65c` se despache. **Experimento**: hacer que `everfall-netd` reproduzca el stream capturado en orden de capture con sus `sequence`, en vez de la escalera sintética.
    - **H1 (sequence)**: el cliente descarta por `sequence` esperada; usar el `sequence` del capture (como el lab) en lugar de un contador propio.
    - **H3 (reensamblado)**: si H1/H2 fallan, comparar los 12 datagramas de chunk campo por campo contra los del lab.
  - Corrección de documentación pendiente: `PRIVATE-CLIENT-RUNBOOK.md:160-176` afirma que rung 15 es "a transport job" y que "no `mov dword [reg+0xA0],2` exists" — ambas falsadas por L34/L36.

- **L5** — corrección importante sobre las mediciones de L4 y anteriores. Probé tres VAs derivadas de los registros 1.400 (`0x146b6eb70` decode entry, `0x146b6f190` type-dispatch, `0x146b6fde3` fallback push) y agregué la lectura del type GUID en el drenador. Resultado: **en el control Python —que llega a InGame— `decodes=0`, `dispatch=0`, `pushes=0`, igual que en el Rust**. Es decir esas tres direcciones **no son esas funciones en 1.460** y todas las corridas que las usaban midieron nada (los `guid` impresos son bytes de instrucción: mi lectura de la cola usa offsets equivocados). Además descubrí que mi hook en `0x146b6fde3` caía **dentro de una instrucción**, y eso mataba al cliente en `WaitingForREPConnection` (explica 3 "cuelgues" que atribuí al cliente).
  - **Mediciones que SÍ están validadas** (se disparan cuando deben, controladas contra el mundo Python):
    | Punto | Python | Rust |
    | --- | --- | --- |
    | `FUN_146455ec0` handler `0x65c` | 1 | **0** |
    | `FUN_14647c210` fallback dispatcher | 1 | **0** |
    | `FUN_145a88140` setter (`[carrier+0xA0]=2`) | 1 | **0** |
    | `FUN_146b6e7c0` drainer | miles | miles |
    | `[carrier+0xA0]` (watchpoint) | 1→2 | queda en 1 |
  - **Conclusión sostenida**: el cliente, contra el Rust, **nunca produce el único dispatch de fallback que en el lab lleva al handler del `0x65c`**. El drenador corre igual en ambos, así que el faltante está en **qué entra a la cola** (el parse/encolado), no en el drenaje ni en el dispatch.
  - **Pendiente para continuar**: localizar en 1.460 (a) el decoder/encolado real y (b) el reader de la cola, por decompilación dirigida (no por VAs heredadas de 1.400). Los registros 1.400 en `client-functions.json` sirven de pista estructural, no de dirección.
  - Nota de método: las VAs heredadas de otro build **no son medición**. Toda dirección nueva debe validarse contra el control Python (debe dispararse) antes de usarse para concluir un negativo.

- **L6** — PRUEBA PAREADA (misma sonda `reverse/probes/client/frida-carrier-queue-depth.py`, mismo cliente). El drenador `FUN_146b6e7c0` saca de la cola en `processor+0x50`, cuyo contador int64 vive en `queue+0x30` (verificado en el propio decompilado: `plVar5 = (longlong *)(piVar12 + 0xc); *plVar5 -= 1`).
  | | Mundo Python | Rust |
  | --- | --- | --- |
  | `drains` | miles | 4672 |
  | `maxDepth` de la cola | **28** | **0** |
  | muestras con `depth > 0` | **1487** | **0** |
  Evidencia: `.azoth/logs/run-20261105-qdepth-{python,rust}/`.
  **Conclusión (binaria y pareada)**: contra el Rust el cliente **no encola ni un solo record inbound**, aunque recibe y ACKea cada datagrama (`Connected`, `SM_CT_ACKS` fluyen). El corte está **aguas arriba de la cola**: en la recepción/ruteo del datagrama al *stream processor*. NO es el dispatch (L38), NO es el cuerpo del mensaje (oráculo = `rep.py` real, `frame.marshal_datagram`/`MessageRecord`/`chunk_replay_payload`), NO son los flags (Rust emite `0x21` single / `0x25` chunked, igual que la referencia).
  - Corrección pareada del control: el `oracle_ladder.py` **sí** importa el código real de la referencia (no es circular); aun así el fallo persiste, lo que confirma que la diferencia no está en el cuerpo de los records de la escalera.
  - **Siguiente instrumento** (nueva unidad, no más VAs heredadas): decompilar en 1.460 el **ruteo inbound** — de `SSL_read`/DTLS a `FUN_146b6e7c0` — buscando la función que decide a qué `stream_processor` (y si) se entregan las app-data de una conexión. Hipótesis a testear con una sonda sobre esa función: el Rust no "registra" su conexión en el processor como el lab, así que sus datagramas se ACKean pero no se encolan.

- **L7** — CADENA PAREADA POR FUNCIÓN (probe `reverse/probes/client/frida-carrier-inbound-chain.py`, tres hooks contiguos y validados por el control):
  | | Mundo Python | Rust |
  | --- | --- | --- |
  | `FUN_146b701b0` parse | 117 → 2187 | **1** |
  | `FUN_146b707d0` type-dispatch | 117 → 2187 | **1** |
  | `FUN_146b6d590` enqueue | 91 → 1805 | **0** |
  Evidencia: `.azoth/logs/run-20261105-chain-{python,rust}/`.
  **Frontera exacta**: contra el Rust, tras la respuesta de registro, **ni un solo record de la escalera llega al parser** del stream processor. El cliente ACKea los datagramas (transport OK) pero el contenido nunca entra al processor. Nombre de la cadena (S2): *parse* `FUN_146b701b0` → *type-dispatch* `FUN_146b707d0` → *enqueue* `FUN_146b6d590` (push al ring, `queue+0x30`) → *drain* `FUN_146b6e7c0` → *fallback dispatch* `FUN_14647c210` → *handler* `0x65c` `FUN_146455ec0` → *setter* `FUN_145a88140` → `[carrier+0xA0]=2`.
  - **DEFECTO CONCRETO EN LO QUE MANDAMOS (candidato raíz)**: el lab emite cada rung del replay con la **secuencia del capture** (`0x15d`→2, `0x40a`→4, `0x1be`→5, **`0x65c`→6**; `rep.py::_send_replay_message` usa `msg.seq` para el chunk 0), mientras nuestro `everfall-netd` numera con su propio contador `post_v3_message_seq` desde 1. El oráculo del test (`oracle_ladder.py`) **también usa 1..N**, así que el "differential test" NO pinnea este campo contra el capture. Si el Carrier del cliente usa la secuencia para aceptar/descartar el stream, esto explicaría que ACKee sin encolar.
  - **Arreglo F4**: llevar en cada `PlannedRecord` la `message_seq`/`reliable_seq` del capture y usarlas (chunk 0 = seq del capture; chunks siguientes = contador corrido, espejando `_send_replay_message`). Luego F5: re-correr el intento en vivo.

- **L8** — H1 (secuencia) REFUTADA por verificación contra el código real. `services/world/src/azoth_world/rep.py::_send_replay_message` (4551) numera **cada** record con su propio contador de sesión (`seq = self.out_msg_seq`, 4695; `c_seq = self.out_msg_seq` por chunk, 4733), inicializado en 1 por `_arm_replay` (2944-2945) — **idéntico** al `post_v3_message_seq` de Rust. Los valores 2/4/5/6 son los **índices del stream capturado** (`0x{idx}_T{type}_{dir}.bin`: 2→0x15d, 4→0x40a, 5→0x1be, 6→0x65c, 16→0x663, 158→0x8), que además intercalan los W del cliente; no son secuencias Carrier. No existe ningún `reliable_sequence` capturado (`javelin/replay_store.py::ReplayMessage` sólo tiene seq/type/body). El oráculo `oracle_ladder.py` con contador desde 1 **sí** es fiel a `rep.py`. → **Se abandona la unidad de fidelidad de secuencia; el arreglo NO va por ahí.** El candidato vuelve a aguas arriba: el **decode/ruteo** que alimenta al parser `FUN_146b701b0` (que contra el Rust corre 1 sola vez).

- **L9** — FRONTERA FINAL de este round (probe `frida-carrier-inbound-chain.py` extendido con el **deframer**). Cadena completa y validada por el control:
  1. *Carrier record deframer/reassembly* `FUN_146ae5a70` (máquina de estados `*param_1` 0/1/2: lee el **vlq32 de longitud**, acumula el cuerpo entre llamadas, y al completarlo llama al parser por vtable +0x10; estado 2 = abort/resync).
  2. *parse* `FUN_146b701b0` → 3. *type-dispatch* `FUN_146b707d0` → 4. *enqueue* `FUN_146b6d590` → 5. *drain* `FUN_146b6e7c0` → 6. *fallback dispatch* `FUN_14647c210` → 7. *handler 0x65c* `FUN_146455ec0` → 8. *setter* `FUN_145a88140` → `[carrier+0xA0]=2`.
  - **Medición contra el Rust (job-97/98)**: `deframe=1 states={"0":1} parse=1 dispatch=1 enqueue=0` en toda la sesión. Contra el mundo Python el deframer corre miles de veces (parse 2677+). **Conclusión: tras la respuesta de registro, NI UN datagrama de la escalera llega siquiera al deframer.** El cliente ACKea a nivel transport pero su Carrier **no entrega** esos bytes al stream de records de la conexión. El defecto está, entonces, en la **entrega Carrier→deframer** (o en que el cliente descarte nuestro tráfico post-registro antes del deframer), NO en el deframer, el parse, el dispatch ni el cuerpo.
  - Nota de método: el hook del deframer en una corrida anterior coincidió con un crash del cliente en character select; en el reintento con el mismo probe el cliente llegó a REP y midió bien, así que el crash fue la falla intermitente del cliente, no el hook.
  - **Siguiente instrumento (F4c)**: hookear en el cliente la **ingesta de app-data del Carrier** — la función que recibe el datagrama desencriptado y lo entrega a la conexión/deframer — y comparar Rust vs Python (cuántos datagramas ingresa el cliente en cada caso, y con qué envelope/seq los acepta). Eso dirá si el cliente **descarta** nuestro tráfico post-registro (envelope/secuencia/estado) o si nunca lo recibe.

- **L10 (F4c)** — PRUEBA PAREADA de la ingesta. Probe nuevo
  `reverse/probes/client/frida-carrier-appdata-ingress.py` (headers de los tres hooks
  verificados contra el exe en disco antes de adjuntar; build privado `97f17df3`).
  Hookea la ingesta de app-data `FUN_146AF3310` (vtable, sin caller E8 en `.text`),
  que llama `FUN_146b10400` (gate de congestión) y luego el deframer
  `FUN_146AE5A70`. Misma sonda, mismo cliente, mismas fases (settle 60 s + patches +
  Play) en ambas ramas.

  | | Mundo Python | Rust (`everfall-netd`) |
  | --- | --- | --- |
  | registros enviados por el servidor | 3.943 replay (+5.103 resends) | 465 `ladder sent` (sin resends) |
  | `ingress` (app-data del cliente) | 847 y **subiendo** | **1**, congelado |
  | `deframe` / `parse` | 847 / 847 (1:1 con ingress) | 1 / 1 |
  | ACKs del cliente al servidor | — | **457 envelopes distintos, `0x6`..`0x1d4`** |
  | rungs | 15→16→17→`InGame` | se queda en 15 (`WaitingForActorGameConnection`) |

  Evidencia: `.azoth/logs/ingress-python.log`, `.azoth/logs/ingress-rust.log`,
  `.azoth/logs/world-python-arm.log`, `.azoth/logs/netd-rust-arm.log`.

  **Corrección de L9.** L9 concluyó "ni un datagrama llega al deframer". F4c muestra
  que el cliente **sí ACKea** el rango de envelopes que la escalera ocupa: en la rama
  Rust mandó `SM_CT_ACKS` con `ack_first=0x6 .. ack_last=0x1d4`, 457 números distintos,
  y la escalera de Rust empieza en envelope 6 (`post_v3_envelope_seq = sequence+1`).
  L9 no midió "no llega": `FUN_146AE5A70` corre **1:1 con la ingesta en Python**
  (847/847), así que el deframer es un buen contador del camino. En Rust la ingesta
  vale 1 y el deframer vale 1, pero el cliente ACKea el rango entero de envelopes.

  **Respuesta binaria a F4c**: el cliente **no descarta** nuestro tráfico por
  envelope/secuencia (los ACKea). El corte está **entre el DTLS del cliente y la ingesta
  de app-data del Carrier**: los datagramas se reciben y se ACKean a nivel
  DTLS/Carrier-ACK, pero `FUN_146AF3310` no se llama para ellos.

  **Hipótesis siguiente, medida y no adivinada.** El único asymmetry de contenido entre
  las dos ramas, ya medido arriba: Python emite **3.943** records de replay y **5.103
  resends**; Rust emite **465** y **cero resends**, y su bundle de estado es **un solo
  record** (`from_emission` codifica `state.encode()` una vez) mientras Python manda el
  `0x08` en cientos de records de 78..46.407 B. Antes de tocar la escalera hay que
  separar "poco tráfico" de "tráfico rechazado": la siguiente medición es la ingesta en
  Rust con la **primera** entrega (`ingress=1` fue el registro del cliente, no del
  servidor), y en paralelo comprobar si el cliente exige un `0x08` inicial con la forma
  del capture (mismo cuerpo `0x9e_T0x8_R.bin`, que Rust ya usa) o una secuencia de
  records que el plan actual no produce.

- **L11 (2026-12-03, offline, sin cliente)** — DIFF de contenido Rust vs Python sobre la
  evidencia de L10. Método: un test temporal condujo `RepSession` con el
  `SM_CONNECT_REQUEST` y la V3 reales de `post_registration.rs` y volcó cada datagrama
  (`.azoth/logs/runs/run-20261203-offline-diff/rust-session-dump.txt`); se comparó con los
  `reply` raw de `world-python-arm.log` y con los payloads que el cliente entregó en
  `ingress-python.log`.

  - **Ingress es por MENSAJE entregado, no por datagrama.** En Python el cliente entrega, en
    orden: respuesta V3 (89 B), `0x15d` ×2, `0x40a`, `0x1be`, `0x65c` (12.708 B, reensamblado),
    `0x651`, `0xa4`, `0x14f`, `0x18a6`, `0xa4`, `0x663`... En Rust entrega **solo la respuesta
    V3** y nada más, aunque ACKea todos los envelopes.
  - **El framing coincide.** Flags `0x21`/`0x25`, canal 0, `seq`/`rel` desde 1 tras la V3
    (seq 0), `num_chunks` total (12 para el `0x65c`, igual que Python), VLQ32 correcto
    (`a2 c6` = 12.706). Los payloads de `0x15d`, `0x40a`, `0x1be`, `0x651` y `0x663` que
    genera Rust son **idénticos byte a byte** a los que el cliente ingirió con Python.
  - **La única diferencia de contenido está en el único mensaje que el cliente sí ingiere**, la
    respuesta `0x3`, campo f3 (`unresolved_block`, 32 B): Python manda el **session_uuid del
    propio cliente** en hex sin guiones (`14ebb013eba6473e88e485f6d45a63d0`, sacado de su V3,
    `rep.py:2270-2280`); Rust manda el literal `AZOTH-stub-session-token-32bytes`
    (`rep.rs:81-88`, decisión escrita: la petición V3 no tiene carta y Rust no la parsea).

  **Hipótesis siguiente (INFERIDA, no medida):** el cliente acepta la respuesta V3 (pasa a
  rung 15) pero con un token que no es su session_uuid no vincula la conexión de actor, así que
  nadie consume los mensajes que el Carrier ya ha ACKeado. Encaja con todo lo medido (ACK sí,
  ingress congelado en 1). **Prueba que la decide:** Rust devuelve el session_uuid de la V3 en
  f3; misma sonda de ingress. Si ingress sube y el `0x65c` despacha → confirmado y f3 se nombra
  `session_token`. Si no → la diferencia está en el ritmo/volumen (Python manda 105 mensajes, Rust 6).

- **L12 (2026-12-03, en vivo) — HIPÓTESIS L11 FALSADA.** Rust (`df6635cc`) devuelve en f3 el
  session uuid del cliente. Medido: el cliente ingiere la respuesta `0x3` con su propio uuid
  (`ingress` muestra `20 64 61 32 33 35 36 …` = `da2356e7c44043bd817c6db34faa9875`), pasa a
  `WaitingForActorGameConnection` y **todo sigue igual**: `ingress=1 deframe=1 parse=1` durante
  toda la sesión, 415 `ladder sent`, y `State(WaitingForActorGameConnection) is timeout` a los
  120 s. El cliente solo manda `SM_CT_ACKS` (1.875 records ch3 sys 0x06) y los dos trozos
  restantes de su V3 (ACKeados). Build privado `97f17df3…` (instalado `30fe6461…`), sin EAC
  (sin proceso EasyAntiCheat, `NewWorld.exe +lc_listWorlds` desde `private-client/`).
  Evidencia: `.azoth/logs/runs/run-20261203-token/` (`netd.log`, `ingress.log`, `Game.log`,
  `private-run.log`).

  El eco del uuid se queda: es lo que hace la referencia y ahora el campo tiene valor con
  sentido, pero **no es el bloqueo**. Como el cliente no ingiere ni siquiera el `0x15d`, que
  es idéntico byte a byte al que sí ingiere con Python, la diferencia tiene que estar en el
  **transporte** (envelopes, ACKs, reenvíos), no en un cuerpo. Diferencias de transporte ya
  vistas y no medidas como causa: Rust envía su `SM_CT_ACKS` tras la V3 con envelope 5 (el
  del cliente) después de haber usado el 6; su keepalive repite el 6; su coalescencia de
  ACKs está invertida (`rep.rs`, comparación sin signo); no reenvía nada.

  **Siguiente medición:** una corrida del mundo Python con `AZOTH_LOG_RAW=1` para tener el
  flujo saliente COMPLETO en crudo, y diff envelope a envelope contra el volcado de Rust.

- **L13 (2026-12-03, en vivo) — primer mensaje post-registro ingerido contra Rust.**
  Corrida Python con `AZOTH_LOG_OUTBOUND_PAYLOADS=1` (`.azoth/logs/runs/run-20261203-python-raw/`,
  `python-stream.jsonl`; `InGame`, 26 `Slice:`): el mundo manda el `0x15d` **en la misma ráfaga**
  que la `0x3` y su keepalive (env 7, 7, 8, 9), antes de que lleguen los trozos 2 y 3 de la V3;
  el cliente responde con un record fiable ch0 `65 c5 0b 2b …` (pong) y sale de
  `WaitingForActorGameConnection` **165 ms** después de la `0x3`. Una sola conexión DTLS
  (peer `127.0.0.1:27000`): la hipótesis "segunda conexión de actor" queda descartada.
  Rust esperaba 300 ms: había portado el camino `POST_V3_ENABLED`, que en la referencia está
  **apagado** (`POST_V3_ENABLED = False`; el replay arma con `replay_next_at = now`).
  Cambio: `HEARTBEAT_OFFSET_MS = 0`. Corrida Rust (`run-20261203-immediate/`): **el cliente
  manda el pong a Rust por primera vez** (env 8, ch0 flags `0x21`, 36 B, `65 c5 0b 2b …`), es
  decir, ingiere el `0x15d`; ACKea todos los envelopes de la escalera (`40 00 17 00 08`, …)
  pero sigue en el rung 15 y cae por timeout a los 120 s. La sonda de ingress se enganchó
  tarde y marcó 0 en toda su ventana: no sirve para decidir si el `0x65c` se ingirió.
  Descartado también: `replay_local_player_uuid` solo reescribe bundles `0x08` (seq ≥ 37),
  posteriores al `0x65c`.

  **Siguiente medición:** la misma corrida con la sonda enganchada en character select ANTES de
  Play (como en L12), para ver cuántos mensajes ingiere tras el pong; y comparar con Python el
  tramo pong → `0x40a` → `0x65c` (Python solo manda `0x40a` después del pong, y entre `0x651`
  y `0x663` manda `0xa4`, `0x14f`, `0x18a6`, `0xa4`, que Rust no manda).

- **L14 (2026-12-03, en vivo) — la sonda de ingress NO cuenta todo lo que el cliente consume.**
  Sonda `frida-carrier-appdata-ingress.py` enganchada en character select ANTES de Play
  (`.azoth/logs/runs/run-20261203-probe-before-play/`), viva 37 sondeos de 10 s:
  `ingress=0 deframe=0 parse=0` en toda la sesión. En esa misma sesión el cliente **sí**
  consumió la `0x3` (`Game.log`: `received registration response from REP`) y el `0x15d`
  (manda el pong `65 c5 0b 2b …` en ch0 flags `0x21`). Así que `FUN_146AF3310` no es "el"
  camino de entrega de mensajes: L10/L12 ("ingress congelado en 1") midieron un camino que
  Python usa y Rust no, no la ingesta en general. Python no comprime (5.773 salientes, todos
  `0x80`), así que la diferencia no es LZ4. Las conclusiones de L10–L12 que dependen de ese
  contador quedan en duda; lo que sigue en pie es el estado del cliente (rung 15, timeout cada
  120 s) y el pong.

  **Siguiente instrumento:** el probe ya validado en L38, `frida-carrier-65c-handler.py` (handler
  `0x65c` `FUN_146455ec0` + setter), que responde directamente si el `0x65c` de Rust llega a su
  handler. Con Python dio `65c=1, setter=1`.

- **L15 (2026-12-03, en vivo) — el `0x65c` de Rust sigue sin llegar a su handler.** Probe de L38
  `frida-carrier-65c-handler.py` (prólogos de las tres VAs comprobados en el exe privado
  `97f17df3…` antes de enganchar), enganchado en character select antes de Play
  (`.azoth/logs/runs/run-20261203-65c-handler/`): `65c=0 setter=0 663=0` durante toda la
  sesión. En la misma sesión el cliente consume la `0x3` y el `0x15d` (pong en ch0). Con
  Python el mismo probe dio `65c=1 setter=1 663=1` (L38). Así que tras el arreglo de L13 el
  cliente consume el ping pero **ni el `0x65c` (troceado) ni el `0x663` (un solo record) llegan a
  sus handlers**. El corte está entre el ping y el `0x40a`/`0x1be`/`0x65c`.

  **Siguiente:** marcas de tiempo en milisegundos en el log del mundo Python (hoy son de segundo)
  y diff alineado en el tiempo, record a record, del tramo pong → `0x663` entre Python y Rust.
  Sospechosos ya visibles: Python manda el `0x40a` solo después del pong y tras ~16 datagramas
  del cliente; manda dos `0x15d` antes (seq 1 y 2), así que su `0x40a` va con seq 3 y el de Rust
  con seq 2; y entre `0x651` y `0x663` manda `0xa4`, `0x14f`, `0x18a6`, `0xa4`.

- **L16 (2026-12-03, en vivo) — RESUELTO: el cliente entra en el mundo contra el servidor Rust.**
  Causa, con nombre: **colisión de envelope entre el ACK y los datos**. Las respuestas
  `SM_CT_ACKS` llevan el número de envelope DEL CLIENTE; el contador de datos de Rust se fijaba
  una sola vez (V3 + 1) y avanzaba de uno en uno, así que alcanzaba números que un ACK ya había
  usado. Reconstruido de `run-20261203-65c-handler/netd.log` (µs): ACK env 7 a +4,0 ms, ACK env 8
  (eco del pong del cliente) a +6,0 ms y el `0x40a` con **env 8** a +41,5 ms. El ping (env 7) salió
  antes que su ACK y llegó (pong); el `0x40a` salió después y no. Sin reenvíos, el canal fiable
  se quedó esperando la seq 2 y nada posterior (`0x65c`, `0x663`) llegó a su handler. Lo mismo
  explica L12: con 300 ms de retraso los ACK 6/7/8 salieron antes que el ping (env 7). Inferido
  (no hay hook del filtro de duplicados), pero el arreglo lo confirma.
  Arreglo (`e84731d0`), la regla de la referencia: en cada datagrama entrante tras la V3,
  `next_out = max(next_out, inbound + 1)` (`rep.py`: `next_out_seq = max(next_out_seq, inbound_env.sequence + 1)`).
  Medido (`.azoth/logs/runs/run-20261203-envelope-ahead/`, build `97f17df3…`, sin EAC, probe de
  L38 enganchado antes de Play): `65c=1 setter=1 663=1` (igual que Python); `Game.log`:
  `WaitingForActorGameConnection` → `WaitingForSpawnPoint` (+266 ms tras la `0x3`) →
  `WaitingForPlayerSpawn` → `InGame`, `JavelinGame::OnConnectionSucceed`. Queda: 0 líneas
  `Slice:` (el terreno no carga) y `State(InGame) is timeout` cada 30 s, porque Rust deja de
  mandar estado al terminar la escalera (Python sigue con su `state-stream`). ladder=281; ch0 in=444; 0;

- **L17 (2026-12-03, en vivo) — transporte fiable.** Cambios: ventana de ACK desde el último
  ACK (`ba5b20d1`), reloj monotónico en `everfall-netd` (`271dc77e`), y reenvío de todo record
  fiable sin ACK con su misma secuencia fiable en un envelope NUEVO (`91871f1e`; `SM_CT_ACKS`
  decodificado en sus tres formas medidas). Corrida (`.azoth/logs/runs/run-20261203-reliable/`):
  el cliente llega a `InGame`; 213 `ladder sent`, 2 `resent` (dos pings) y como máximo 2 records
  en vuelo, o sea que los ACK del cliente sí liquidan los records. Siguen los
  `State(InGame) is timeout` cada 30 s (esperado: es actividad de mundo, no transporte;
  `research/docs/AFTER-INGAME.md`).

- **L18 (2026-12-03) - la hora del servidor.** El `0x1098` vivo trae un marco que el
  atlas no describía: 16 bytes de actor id, luego `00 01 <tipo>`, luego la cabeza de dos
  `u64`; el marcador está en el offset 17 del payload del record, no en 0 ni en 24, así que
  `parse_inbound_request` de Python (que prueba 0 y 24) lo acierta por casualidad. El
  decodificador nuevo BUSCA el marcador y devuelve la cabeza. Medido además que los 16 bytes
  ANTES del marcador NO son la palabra de la cabeza en ningún orden de bytes probado
  (big-endian, little-endian y cruzados): por eso no se llaman target.
  Cambios: `everfall-wire::typed_message`, `everfall_sim::WorldClock` (origen capturado +
  tiempo transcurrido, saturante), `RepSession::answer_time` que compone `0x1096`/`0x1097`
  desde el reloj y los manda fiables, y `everfall-netd` que responde en cuanto aprende la
  faceta. Commit `38e10005`; atlas `ff4fbfca`.
  Lo que NO está medido: la unidad y la época de `time_of_day`. El atlas guarda la
  aritmética (ns contra una época ~2000-06-02) y la rechaza como medición; por eso el campo
  sigue `layout-only` y `WorldClock` usa el origen de la captura como valor ELEGIDO.
  PENDIENTE: la prueba en vivo (`time reply sent`, y si los timeouts de `InGame` cambian).

- **L19 (2026-12-03, en vivo) - la hora no se puede probar aún.** Dos corridas contra
  `everfall-netd` con la hora implementada (`38e10005`): `.azoth/logs/runs/run-20261203-time/`
  y `run-20261203-time-night/`. En las dos el cliente llega a `InGame`, `rep reply sent` sale,
  331 / 183 `ladder sent`, cero errores, y el watchdog de `InGame` salta cada 30 s igual que
  antes. En las dos, **cero `0x1098`**: `time answered` nunca aparece y el servidor nunca
  aprende la faceta. El cliente SÍ manda su stream de input (`0x635`, records de 239 y 1115 B).
  Contra Python el mismo cliente manda `0x1098` 4 s después de `InGame`
  (`run-20261203-python-raw/python-stream.jsonl`) y tampoco tiene `Slice:` hasta 5 s después.
  Conclusión medida: el orden del plan estaba mal, la hora depende del stream `0x08`, no al
  revés. El código de la hora queda, con sus tests; la prueba en vivo espera el paso 4.

- **L20 (2026-12-03, implementación) - el stream `0x08` del jugador local, en Rust.** El paso 4 del
  orden cambiado: `PostV3Ladder` guarda el bundle tipado y `RepSession::tick`, al drenar el plan,
  reemite ese mismo bundle (record 1, nueve fragmentos tipados) cada `STATE_STREAM_PERIOD_MS` = 250 ms,
  troceado al corte medido de 1100 B con 4 ms entre chunks. El único byte que cambia es el contador de
  replicación, re-codificado como varint de prefijo (nunca escrito en su sitio) desde
  `STATE_STREAM_SEQ_FLOOR` = 0x80, uno por encima de todo contador capturado, porque el gate
  unreliable-replication del cliente descarta un bundle cuyo contador no supere su high-water. El rung
  de estado del plan conserva el contador de la captura, que es lo que manda primero la referencia.
  Medido en tests: el plan sigue saliendo entero (23 registros, bytes idénticos al oráculo de Python),
  y tras él el stream sale con los contadores avanzando y el primer bundle justo un `MESSAGE_INTERVAL_MS`
  después del último rung. **NO medido en vivo**: ninguna sesión desde que el stream existe, así que
  no se sabe todavía si el cliente pasa de `Slice:` = 0 ni si manda `0x1098`.

- **L21 (2026-12-03, en vivo) - el stream sale y el cliente no lo acepta. Y un fallo de método propio.**
  Corrida \`.azoth/logs/runs/run-20261203-stream3/\`: el cliente llega a \`InGame\`, el servidor manda
  2101 datagramas tras \`InGame\` (1571 de ellos chunks de estado de 1114 B), cero errores de framing,
  cero reenvios. El cliente **no acepta nada**: su log tiene UNA sola linea \`ReceiveStateBundle\` en toda
  la sesion, un \`clientContext == nullptr\` skip, y nunca emite el stream de input \`0x635\` que si emite
  contra Python. \`Slice:\` = 0, cero \`0x1098\`, la hora sigue sin ejercitarse.

  **Fallo de metodo (importante):** las dos primeras corridas de hoy (\`run-20261203-stream/\` y
  \`run-20261203-stream2/\`) usaron un \`everfall-netd.exe\` compilado a las 13:03, ANTES del cambio, porque
  el proceso en marcha bloqueaba la recompilacion y \`cargo\` fallo con \`Access is denied\` sin que lo
  leyera. Sus "164 ladder sent" eran solo la escalera; el stream no existia en ese binario. Antes de
  relanzar hay que parar el proceso, recompilar y comprobar \`LastWriteTime\` del binario. Medido: sin ese
  paso la sesion "no prueba nada" y parece un negativo del codigo cuando era un binario viejo.

  **Contraste con Python:** en \`run-20261203-python-raw/\` el mismo cliente tiene TAMBIEN un solo skip de
  \`clientContext == nullptr\` y \`Slice:\` = 0 en ese log concreto; el render de Python esta en otra corrida.
  Asi que el skip no distingue los dos casos por si solo. Lo que si distingue: el cliente manda
  \`0x635\` (records de 265/266 B) contra Python y aqui no. La diferencia esta en lo que el cliente ACEPTA,
  no en lo que recibe.
