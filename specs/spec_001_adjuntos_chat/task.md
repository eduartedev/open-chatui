# Tareas 001 — Adjuntos en el chat

Desglose de [plan.md](plan.md) para implementar [spec.md](spec.md). Cada tarea dura menos de 30 minutos. El orden es de dependencia: no empezar una tarea si falta alguna de las que lista.

Constitución: al cerrar cada tarea, `cargo test` y `npm run types:check` en verde. Si la tarea toca UI, también `npm run check` y revisión en navegador.

Marcar `[x]` solo cuando se cumpla su línea **Hecho cuando:**.

---

## Fase A — Datos

- [x] **T01 — Migración** `attachments`
  - RF: RF-16, RF-21
  - Depende de: —
  - Crear la tabla `attachments` según el modelo de datos del plan (FKs a `messages` y `chats` con cascade, índices).
  - Hecho cuando: `cargo run -- migrate` aplica la migración y `cargo test` más `npm run types:check` siguen en verde.

- [x] **T02 — Modelo** `Attachment`**, policy y factory**
  - RF: RF-16, RF-21, RF-22, RF-23
  - Depende de: T01
  - Crear `src/models/attachment.rs` (modelo, enum de tipo, policy por dueño del chat, factory) y reexportarlo en `src/models/mod.rs`. Relacionar `Message` y `Chat` con adjuntos.
  - Hecho cuando: existe un test que crea un `Attachment` con factory y la policy deniega a un usuario que no es dueño; `cargo test` y `npm run types:check` en verde.

---

## Fase B — Clasificación y extracción (sin LLM)

- [x] **T03 — Detectar tipo admitido**
  - RF: RF-07, RF-08, RF-09, RF-12
  - Depende de: —
  - En `src/services/attachments/`: PNG, JPEG, WebP y GIF por contenido; PDF por contenido; texto plano por extensión cerrada (txt, md, csv, json y código fuente). BMP y el resto no se admiten.
  - Hecho cuando: tests unitarios aceptan un PNG real y un `.txt`, y rechazan un `.exe` y un BMP; `cargo test` y `npm run types:check` en verde.

- [x] **T04 — Leer texto plano del adjunto**
  - RF: RF-08, RF-11, RF-35
  - Depende de: T03
  - Extraer el texto completo de un archivo de texto admitido, sin recortar a 32 000 caracteres.
  - Hecho cuando: un test lee un `.txt` de más de 32 000 caracteres y obtiene el contenido entero; `cargo test` y `npm run types:check` en verde.

- [x] **T05 — Extraer texto de PDF**
  - RF: RF-09, RF-11, RF-12
  - Depende de: T03
  - Añadir la crate de extracción de texto PDF. PDF con texto → texto usable. PDF sin texto extraíble → no cumple. Sin OCR.
  - Hecho cuando: un test extrae texto de un PDF fixture con texto y marca como no usable un PDF fixture sin texto; `cargo test` y `npm run types:check` en verde.

- [x] **T06 — Action** `accept_attachments` **(tamaño, tipo, PDF, persistencia)**
  - RF: RF-03, RF-07, RF-08, RF-09, RF-12, RF-13, RF-16
  - Depende de: T02, T04, T05
  - Clasificar cada archivo. Más de 20 MiB, tipo no admitido o PDF sin texto: no se persiste y no se marca para el modelo. Tipo y tamaño válidos: guardar bytes en disco `local` y fila `attachments` con `extracted_text` cuando aplique. Devolver lista de omitidos con motivo.
  - Hecho cuando: un test con disco fake persiste un `.txt` válido, no persiste un archivo > 20 MiB y devuelve el aviso de tamaño; `cargo test` y `npm run types:check` en verde.

---

## Fase C — Envío HTTP del mensaje

- [x] **T07 —** `LimitUploads` **y tope de 10 en la ruta de mensajes**
  - RF: RF-02, RF-03, RF-33
  - Depende de: —
  - En `POST /chats/{chat}/messages`, subir el límite multipart por encima de 10 × 20 MiB. El handler se queda con los 10 primeros archivos y registra el aviso de exceso.
  - Hecho cuando: un POST multipart con un archivo de más de 16 MB ya no responde 413 por el límite por defecto; un POST con 11 adjuntos deja 10 y marca `file_limit_exceeded`; `cargo test` y `npm run types:check` en verde.

- [x] **T08 —** `messages::store` **acepta texto opcional y archivos**
  - RF: RF-01, RF-04, RF-05, RF-06, RF-34
  - Depende de: T06, T07
  - Multipart: texto escrito sigue con tope 32 000. Texto vacío permitido si hay adjuntos usables. Sin texto y sin adjuntos usables: no crear mensaje ni llamar al modelo. Seguir autorizando dueño y rate limit actuales.
  - Hecho cuando: tests HTTP cubren solo-adjuntos (crea mensaje) y envío vacío (no crea mensaje); un texto de 32 001 caracteres sigue en 422; `cargo test` y `npm run types:check` en verde.

- [x] **T09 — Título del chat si el primer mensaje es solo adjuntos**
  - RF: RF-05
  - Depende de: T08
  - Si no hay texto, el título automático usa el nombre visible del primer adjunto aceptado, recortado a 60 caracteres.
  - Hecho cuando: un test envía solo un adjunto en un chat “New chat” y el título pasa a ser el nombre de ese archivo (o su recorte); `cargo test` y `npm run types:check` en verde.

---

## Fase D — Visión y cliente LLM

- [x] **T10 — Mensaje de completion con partes de texto e imagen**
  - RF: RF-10, RF-30, RF-31
  - Depende de: —
  - Ampliar el tipo de mensaje del cliente LLM para poder llevar texto y, cuando corresponda, imagen. El envío solo-texto actual debe seguir funcionando.
  - Hecho cuando: los tests actuales de chat (`tests/chats.rs`) siguen pasando y un test del cliente arma un payload con parte de imagen; `cargo test` y `npm run types:check` en verde.

- [x] **T11 — Consultar al modelo si admite visión**
  - RF: RF-27, RF-28, RF-29
  - Depende de: T10
  - Obtener la visión del modelo del chat vía el provider, solo en URL local/privada. Si el listado no trae visión, consultar el detalle del modelo. Leer capacidades tanto en objeto `{ vision: true }` como en lista Ollama (`["completion","vision",…]`). Emparejar nombres con o sin `:latest`. En local, la consulta en vivo prevalece sobre el JSON guardado. Si no se puede obtener, tratar como “no enviar imágenes”. No usar `capabilities.vision` por defecto ni heurística por nombre.
  - Hecho cuando: con `client::fake`, un modelo que declara visión (objeto o lista) devuelve verdadero, uno que declara que no devuelve falso, un fallo de consulta devuelve desconocido, y `abliterant/qwen3.5-rana` empareja con `…:latest`; `cargo test` y `npm run types:check` en verde.

- [x] **T12 — Discovery asocia visión por modelo**
  - RF: RF-27, RF-32
  - Depende de: T11
  - Migrar `providers.models` a lista `{ name, vision }`. Discovery rellena visión cuando el listado la entrega; si no, consulta el detalle de cada modelo local. Adaptar alta/edición de providers y tests existentes que asumen `Vec<String>`. Sin interruptor manual de visión en Settings.
  - Hecho cuando: `tests/providers.rs` crea y descubre modelos con el nuevo formato; una URL no local sigue rechazada; `cargo test` y `npm run types:check` en verde.

- [x] **T13 —** `send_message` **incluye adjuntos en la petición**
  - RF: RF-10, RF-11, RF-12, RF-14, RF-15, RF-28, RF-31, RF-35
  - Depende de: T08, T10, T11
  - Armar el historial: texto escrito + `extracted_text` de adjuntos aún existentes. Imágenes solo si el modelo admite visión. Imagen válida sin visión + otro contenido: se persiste, no va al modelo, hay aviso. Solo imágenes sin visión: rechazo RF-06 (422) tras filtrar visión. Turnos posteriores reutilizan adjuntos no borrados.
  - Hecho cuando: tests con `client::fake` afirman que la petición lleva imagen si hay visión, no la lleva si no hay visión o es desconocida, lleva el texto extraído completo, y solo-imagen sin visión responde 422; `cargo test` y `npm run types:check` en verde.

- [x] **T14 — Avisos de omitidos en el flujo SSE**
  - RF: RF-13, RF-14, RF-26, RF-29, RF-33
  - Depende de: T13
  - El servidor informa archivos no enviados al modelo y el exceso de 10, con motivo de alto nivel, en el mismo flujo de envío (no flash Inertia).
  - Hecho cuando: un POST mixto (válido + inválido) deja en la respuesta SSE (o cuerpo observable del test) los nombres omitidos y el motivo; `cargo test` y `npm run types:check` en verde.

---

## Fase E — Historial, descarga y borrado

- [x] **T15 — Props Inertia del Show con metadatos de adjuntos**
  - RF: RF-17, RF-24
  - Depende de: T08
  - Cada mensaje incluye `{ id, original_name, kind, byte_size }`. Sin `storage_path`, sin `extracted_text`, sin bytes, sin `api_key`.
  - Hecho cuando: `GET /chats/{id}` Inertia tiene los metadatos y no contiene `storage_path` ni `extracted_text`; `cargo test` y `npm run types:check` en verde.

- [x] **T16 —** `attachments::show` **descarga o previsualiza**
  - RF: RF-18, RF-22, RF-23, RF-24
  - Depende de: T02, T15
  - Sub-recurso autorizado. Dueño: 200 y bytes. Ajeno: 404. Disco privado; no URL pública `/storage`.
  - Hecho cuando: el dueño descarga un adjunto y obtiene los mismos bytes; `cargo test` y `npm run types:check` en verde.

- [x] **T17 —** `attachments::destroy` **borra un adjunto**
  - RF: RF-19, RF-22, RF-23
  - Depende de: T13, T16
  - Borrar fila y archivo. Un turno posterior no incluye ese `extracted_text` ni esa imagen en la petición al modelo. Ajeno: 404.
  - Hecho cuando: tras `DELETE`, el disco fake ya no tiene el archivo y el siguiente envío al fake del provider no incluye ese contenido; `cargo test` y `npm run types:check` en verde.

- [x] **T18 — Borrar chat limpia archivos de adjuntos**
  - RF: RF-20
  - Depende de: T16
  - Al borrar el chat, cascade de filas y borrado de bytes en disco. Descarga posterior: 404.
  - Hecho cuando: tras borrar el chat, `attachments::show` responde 404 y el disco fake no conserva el archivo; `cargo test` y `npm run types:check` en verde.

- [x] **T19 — Aislamiento con** `AUTH_REQUIRED=true`
  - RF: RF-22, RF-23
  - Depende de: T16, T17
  - En `tests/auth_toggle.rs` (o `tests/attachments.rs`): usuario no dueño no ve ni borra adjuntos ajenos.
  - Hecho cuando: show y destroy de adjunto ajeno responden 404 sin filtrar nombre ni ruta; `cargo test` y `npm run types:check` en verde.

---

## Fase F — Interfaz

- [x] **T20 — Composer: elegir archivos y tope de 10**
  - RF: RF-01, RF-02, RF-25, RF-26, RF-33
  - Depende de: T08
  - Selector, lista previa, si se eligen más de 10 solo se agregan 10 y aviso en español. Enviar habilitado con solo adjuntos.
  - Hecho cuando: en navegador, elegir 11 archivos deja 10 en la lista y muestra el aviso de límite; `npm run types:check` y `npm run check` en verde.

- [x] **T21 — Composer: aviso de tamaño o tipo detectable**
  - RF: RF-03, RF-25, RF-26
  - Depende de: T20
  - Antes de enviar, marcar en la lista los que el cliente puede detectar como no enviables (tamaño > 20 MiB o extensión no admitida).
  - Hecho cuando: en navegador, un archivo > 20 MiB aparece como no enviable antes del POST; `npm run types:check` y `npm run check` en verde.

- [x] **T22 — Show: envío multipart + SSE y avisos**
  - RF: RF-04, RF-05, RF-13, RF-14, RF-15, RF-26, RF-29
  - Depende de: T14, T20
  - `Show.svelte` envía `FormData` y sigue leyendo SSE. Muestra avisos de omitidos y de modelo sin visión, en español.
  - Hecho cuando: en navegador, un envío con un `.txt` válido y un `.exe` obtiene respuesta del asistente y muestra el `.exe` como omitido; `npm run types:check` y `npm run check` en verde.

- [x] **T23 — MessageList: ver, descargar y borrar adjunto**
  - RF: RF-17, RF-18, RF-19, RF-26
  - Depende de: T15, T16, T17, T22
  - Historial muestra adjuntos; imagen vía endpoint autorizado; descarga con nombre visible; borrar adjunto lo quita de la lista.
  - Hecho cuando: en navegador se ve la imagen, se descarga el archivo y al borrarlo desaparece del mensaje; `npm run types:check` y `npm run check` en verde.

- [x] **T24 — Discovery de providers con el nuevo formato de modelos**
  - RF: RF-32
  - Depende de: T12
  - Las pantallas de Settings que listan o descubren modelos aceptan `{ name, vision }` sin ofrecer interruptor manual de visión.
  - Hecho cuando: en navegador, descubrir modelos de un provider local sigue rellenando la lista y se puede guardar el provider; `npm run types:check` y `npm run check` en verde.

---

## Fase G — Cierre

- [x] **T25 — Calidad de proyecto**
  - RF: criterio 13 del spec; constitución §6 y §7
  - Depende de: T19, T23, T24
  - Pasar la puerta completa de calidad.
  - Hecho cuando: `cargo test`, `npm run types:check`, `cargo clippy --all-targets`, `cargo fmt` y `npm run check` terminan sin errores.

- [x] **T26 — Revisión en navegador (escritorio y móvil)**
  - RF: criterio 14 del spec; constitución §7
  - Depende de: T25
  - Recorrer selección, aviso de 10, omitidos, previsualización, descarga y borrado en viewport de escritorio y en el layout móvil existente.
  - Hecho cuando: esos flujos se completan en ambos viewports sin error de UI ni de envío.

---

## Mapa RF → tareas

| RF | Tareas |
|----|--------|
| RF-01 | T08, T20 |
| RF-02 | T07, T20 |
| RF-03 | T06, T07, T21 |
| RF-04 | T08, T22 |
| RF-05 | T08, T09, T22 |
| RF-06 | T08 |
| RF-07 | T03, T06 |
| RF-08 | T03, T04, T06 |
| RF-09 | T03, T05, T06 |
| RF-10 | T10, T13 |
| RF-11 | T04, T05, T13 |
| RF-12 | T03, T05, T06, T13 |
| RF-13 | T06, T14, T22 |
| RF-14 | T13, T22 |
| RF-15 | T13, T22 |
| RF-16 | T01, T02, T06 |
| RF-17 | T15, T23 |
| RF-18 | T16, T23 |
| RF-19 | T17, T23 |
| RF-20 | T18 |
| RF-21 | T01, T02 |
| RF-22 | T02, T16, T17, T19 |
| RF-23 | T02, T16, T17, T19 |
| RF-24 | T15, T16 |
| RF-25 | T20, T21 |
| RF-26 | T14, T20, T21, T22, T23 |
| RF-27 | T11, T12 |
| RF-28 | T11, T13 |
| RF-29 | T11, T14, T22 |
| RF-30 | T10 |
| RF-31 | T10, T13 |
| RF-32 | T12, T24 |
| RF-36 | T11, T12 |
| RF-33 | T07, T14, T20 |
| RF-34 | T08 |
| RF-35 | T04, T13 |
