# Plan 001 — Adjuntos en el chat

Plan de implementación de [spec.md](spec.md). Sin código. Cumple [docs/CONSTITUTION.md](../../docs/CONSTITUTION.md): capas finas, handlers por recurso, factory y policy junto al modelo, chat y LLM en actions/services, SQLite, tests como puerta, UI verificada en navegador.

Las APIs concretas se tomarán de la documentación Markdown de `laravel-rust` 0.2.0 (`filesystem.md`, `requests.md`, `validation.md`, `middleware.md`, `testing.md`) en el momento de implementar.

## Objetivo

Cerrar el spec 001: adjuntos por mensaje, filtrado antes del modelo, visión obtenida del modelo, envío multimodal y de texto extraído, historial con descarga y borrado, aislamiento por dueño.

## Módulos

Cada módulo indica responsabilidad y RF que cubre.

### Datos y persistencia

| Módulo | Responsabilidad | RF |
|--------|-----------------|----|
| `database/migrations/` (nueva migración) | Tabla `attachments` y ampliación de `providers.models` para guardar visión por modelo. | RF-16, RF-21, RF-32 |
| `src/models/attachment.rs` | Modelo `Attachment`, enum de tipo, policy y factory en el mismo archivo. Relación con `Message` y `Chat`. | RF-16, RF-17, RF-21, RF-22, RF-23 |
| `src/models/message.rs` | Relación uno-a-muchos hacia adjuntos. | RF-16, RF-17 |
| `src/models/chat.rs` | Borrado de chat dispara limpieza de archivos (junto con cascade de mensajes). | RF-20 |
| `src/models/provider.rs` | Listado de modelos deja de ser solo nombres: cada modelo puede llevar si admite visión, obtenido del provider/modelo. | RF-27, RF-32 |
| `src/models/mod.rs` | Reexportar `Attachment` y su policy/factory. | RF-16 |

### HTTP

| Módulo | Responsabilidad | RF |
|--------|-----------------|----|
| `src/http/handlers/chats/messages.rs` | `store` acepta texto opcional y hasta 10 archivos. Valida 32 000 caracteres solo en el texto escrito. Rechaza envío vacío. Pasa archivos al action de envío. | RF-01, RF-02, RF-04, RF-05, RF-06, RF-33, RF-34 |
| `src/http/handlers/chats/attachments.rs` | Sub-recurso: `show` (descarga o previsualización autorizada) y `destroy` (borrado individual). Recurso ajeno → 404. | RF-18, RF-19, RF-22, RF-23, RF-24 |
| `src/http/handlers/chats/mod.rs` | `show` incluye metadatos de adjuntos (id, nombre visible, tipo, tamaño), nunca ruta interna ni bytes. `destroy` del chat borra archivos en disco. | RF-17, RF-20, RF-24 |
| `src/http/handlers/providers.rs` | Discovery asocia visión por modelo. Si el listado solo trae nombres, consulta el detalle de cada modelo local. Sigue restringido a loopback/red privada. | RF-27, RF-32, RF-36 |
| `src/routes/web.rs` | Rutas del sub-recurso de adjuntos. En `POST /chats/{chat}/messages`: timeout largo ya existente y `LimitUploads` suficiente para 10 × 20 MiB. | RF-01, RF-03, RF-18, RF-19 |

El framework limita por defecto un multipart a 16 MB. Sin subir ese tope en la ruta de mensajes, un archivo de 20 MiB no llegaría al handler (docs `middleware.md`, `LimitUploads`).

### Dominio de chat y adjuntos

| Módulo | Responsabilidad | RF |
|--------|-----------------|----|
| `src/actions/chat/send_message.rs` | Crear mensaje de usuario aunque el texto esté vacío si hay adjuntos usables. Armar historial con texto de adjuntos e imágenes solo si hay visión. Título inicial: texto o, si no hay, nombre del primer adjunto usable. | RF-04, RF-05, RF-10, RF-11, RF-15, RF-28, RF-31, RF-35 |
| `src/actions/chat/accept_attachments.rs` (nuevo) | Clasificar cada archivo: cumple / no cumple. Motivos: tamaño, tipo, PDF sin texto, imagen sin visión. Los que no cumplen no entran a la petición al modelo. Persistir los aceptados para historial. Devolver avisos. | RF-03, RF-07, RF-08, RF-09, RF-12, RF-13, RF-14, RF-16 |
| `src/actions/chat/mod.rs` | Exportar los actions nuevos. | — |

### Servicios

| Módulo | Responsabilidad | RF |
|--------|-----------------|----|
| `src/services/llm/mod.rs` | El mensaje de completion deja de ser solo `content: String`. Puede llevar partes de texto y de imagen. | RF-10, RF-30, RF-31 |
| `src/services/llm/openai_compatible.rs` | Armar `/chat/completions` con contenido multimodal cuando haya imágenes. Consultar al modelo (o al detalle del modelo en el provider) si admite visión. Discovery deja de devolver únicamente nombres. Sigue sin mandar `Authorization` si la clave está vacía o es `none`. Sigue normalizando `/v1`. | RF-27, RF-28, RF-29, RF-30, RF-32, RF-36 |
| `src/services/llm/model_vision.rs` | Resolver visión: consulta en vivo en URL local; lee capacidades en objeto o en lista (Ollama); empareja nombres con o sin `:latest`. | RF-27, RF-28, RF-29, RF-36 |
| `src/services/attachments/` (nuevo, pequeño) | Detectar tipo real, leer texto plano, extraer texto de PDF. Sin OCR. | RF-07, RF-08, RF-09, RF-12 |

Constitución §1: no hay extractor PDF en el stack. Hace falta una dependencia nueva solo para extraer texto de PDF. Alternativa descartada más abajo.

### Soporte

| Módulo | Responsabilidad | RF |
|--------|-----------------|----|
| `src/support/local_llm_url.rs` | Sin cambio de regla: discovery y consulta de visión solo a URL local/privada ya permitida. | RF-27, constitución §5 |
| Disco `local` (`storage/app/private`) | Guardar bytes con nombre generado por el framework, no con el nombre del cliente. | RF-16, RF-20, RF-24 |

### Interfaz

| Módulo | Responsabilidad | RF |
|--------|-----------------|----|
| `resources/js/components/chat/Composer.svelte` | Selector de archivos, lista previa, tope de 10 (solo se agregan 10 y se avisa), aviso de tamaño/tipo detectable en cliente, envío sin texto si hay adjuntos, textos en español. | RF-01, RF-02, RF-25, RF-26, RF-33, RF-34 |
| `resources/js/components/chat/MessageList.svelte` | Mostrar adjuntos, previsualizar imágenes vía endpoint autorizado, descargar, borrar adjunto. | RF-17, RF-18, RF-19, RF-26 |
| `resources/js/pages/Chats/Show.svelte` | Envío `multipart` + SSE. Mostrar avisos de archivos no enviados al modelo. Recargar mensajes con adjuntos. | RF-04, RF-05, RF-13, RF-14, RF-15, RF-29 |
| `resources/js/pages/Settings/Providers/` | El discovery puede mostrar o conservar la visión por modelo; no hay interruptor manual de visión. | RF-27, RF-32 |

### Tests y calidad

| Módulo | Responsabilidad | RF |
|--------|-----------------|----|
| `tests/attachments.rs` (nuevo) | Feature tests HTTP de adjuntos. | Criterio 13 del spec; constitución §6 |
| `tests/chats.rs` | Ajustar envío de mensaje: texto vacío con adjuntos; tope 32 000 del texto escrito. | RF-05, RF-06, RF-34 |
| `tests/providers.rs` | Discovery sigue devolviendo modelos; ahora puede incluir visión por modelo. | RF-32 |
| `tests/auth_toggle.rs` | Con `AUTH_REQUIRED=true`, adjunto ajeno → 404. | RF-22, RF-23 |

## Modelo de datos

SQLite. Identificadores en inglés.

### `attachments` (nueva)

| Campo | Tipo lógico | Notas |
|-------|-------------|--------|
| `id` | entero | PK |
| `message_id` | FK → `messages`, cascade on delete | Dueño vía mensaje → chat → user |
| `chat_id` | FK → `chats`, cascade on delete | Facilita borrar archivos al borrar el chat |
| `original_name` | texto | Nombre visible y de descarga; nunca se usa como ruta |
| `storage_path` | texto | Ruta relativa en disco `local`; no sale en props Inertia |
| `kind` | texto | `image`, `text`, `pdf` |
| `mime` | texto | Tipo detectado por contenido o, en texto plano, por extensión |
| `byte_size` | entero | Tamaño en bytes; tope 20 × 1024 × 1024 |
| `extracted_text` | texto nullable | Texto plano o texto extraído del PDF; vacío en imágenes |
| `sent_to_model` | booleano | Si en el envío original se incluyó en la petición |
| `created_at` / `updated_at` | timestamps | |

Índices: `(message_id)`, `(chat_id)`.

### `messages` (existente)

Sin columnas nuevas. `content` sigue siendo el texto escrito (puede quedar vacío si el mensaje es solo adjuntos). El texto de adjuntos no se copia a `content`, para no mezclar el tope de 32 000 con RF-35.

### `providers` (existente)

`models` deja de ser solo una lista de strings. Pasa a una lista de objetos `{ name, vision }` donde `vision` es verdadero, falso o desconocido. `capabilities.vision` del provider deja de ser la fuente de verdad (hoy nace en `false` y no se consulta al modelo).

### Disco

Bytes en disco `local` (privado). Descarga y previsualización solo por `attachments::show` autorizado.

### Relaciones

```text
User 1──* Chat 1──* Message 1──* Attachment
Chat 1──* Attachment
Chat *──1 Provider
```

Al borrar un `Attachment`, se borra la fila y el archivo. Al borrar un `Chat`, cascade de mensajes y adjuntos, y borrado de archivos en disco.

### Props Inertia (Show)

Por mensaje: lista de `{ id, original_name, kind, byte_size }`. Sin `storage_path`, sin `extracted_text`, sin bytes. La previsualización de imagen pide `GET` autorizado.

## Decisiones justificadas

Cada decisión nombra la alternativa descartada.

### D1. Multipart en el mismo `POST` del mensaje

**Decisión:** El compositor envía texto y archivos juntos a `POST /chats/{chat}/messages`. La respuesta sigue siendo SSE.

**Por qué:** Un solo gesto de usuario (RF-01, RF-04). El handler actual ya es el punto de envío.

**Descartada:** Subir archivos antes y mandar solo ids en un segundo POST. Añade adjuntos huérfanos, otra ruta y otro estado de UI.

### D2. Filtrar en servidor; el cliente solo anticipa

**Decisión:** Tipo, tamaño, PDF sin texto y visión se deciden en servidor. El cliente avisa tamaño, cantidad y tipo cuando puede (RF-25). Lo que no cumple no se envía al modelo (RF-12).

**Por qué:** El cliente no puede fiarse; el framework detecta PNG/PDF por contenido, no por el nombre. El texto plano no tiene firma: se acepta por extensión acordada.

**Descartada:** Confiar solo en el navegador. Un archivo renombrado llegaría al modelo.

### D3. Más de 10 archivos: se quedan 10

**Decisión:** Cliente y servidor conservan los 10 primeros en el orden de selección y notifican el exceso (RF-33). El envío no se cancela por ese exceso.

**Por qué:** Decisión de producto ya cerrada.

**Descartada:** Rechazar el envío entero. Contradice RF-33.

### D4. Tope 20 MiB binarios; `LimitUploads` en la ruta

**Decisión:** Archivo > 20 × 1024 × 1024 bytes no se envía al modelo (RF-03). La ruta de mensajes sube el límite multipart por encima de 10 × 20 MiB más el texto del formulario.

**Por qué:** El default del framework es 16 MB por formulario; si no se sube, RF-03 ni se evalúa: responde 413.

**Descartada:** Dejar el límite global en 16 MB. Rompe el spec. Descartada también: subir el límite en todas las rutas.

### D5. Disco privado + metadatos en SQLite

**Decisión:** Bytes en `storage/app/private`. Metadatos en `attachments`.

**Por qué:** Hasta ~200 MiB por mensaje. Encaja con el disco `local` del framework. Constitución: SQLite para datos de la app, no como almacén de blobs grandes.

**Descartada:** Guardar el binario en SQLite. Infla la base, complica backups y la lectura de historial. Descartada: disco `public` o URL `/storage/...`, porque saltaría la policy (RF-24).

### D6. Persistir lo aceptado para historial; no persistir lo que no cumple tipo/tamaño/PDF

**Decisión:** Tipo o tamaño inválido, o PDF sin texto: no se guarda y no va al modelo. Imagen válida en modelo sin visión: no va al modelo; sí se guarda para historial y descarga, con aviso (RF-13, RF-15, RF-17).

**Por qué:** El usuario pidió historial y descarga de adjuntos. Una imagen que el modelo no puede ver sigue siendo un archivo del mensaje.

**Descartada:** No guardar imágenes si no hay visión. El historial perdería el archivo. Descartada: guardar también ejecutables u otros tipos no admitidos.

### D7. Texto extraído en la fila del adjunto

**Decisión:** Guardar `extracted_text` al aceptar texto o PDF. Los turnos siguientes leen esa columna. Al borrar el adjunto, desaparece del contexto (RF-19, RF-31, RF-35).

**Por qué:** No reextraer PDF en cada turno. El tope de 32 000 no aplica a este texto.

**Descartada:** Meter el texto extraído dentro de `message.content`. Choca con RF-34/RF-35 y con el título automático. Descartada: releer y reextraer el archivo en cada turno.

### D8. Visión: consultar al modelo; si no se puede saber, no enviar imágenes

**Decisión:** Antes de enviar imágenes, obtener del modelo del chat si admite visión (RF-27, RF-28). En URL local se consulta en vivo; si esa consulta da una señal clara, prevalece sobre el JSON guardado del provider. El discovery guarda esa señal por modelo (RF-32). Si el listado OpenAI-compatible solo trae nombres, se consulta el detalle de cada modelo. Ollama declara capacidades como lista (`"vision"` dentro de `capabilities`). Strata declara modalidades de entrada del modelo cargado. Los identificadores que solo difieren por `:latest` son el mismo modelo (RF-36). Si no se puede obtener, no se envían imágenes y se avisa (RF-29). `capabilities.vision` del provider no decide.

**Por qué:** El spec prohíbe el valor por defecto y el interruptor manual. En la máquina de desarrollo, `GET /v1/models` de Ollama no trae visión y `POST /api/show` sí (`abliterant/qwen3.5-rana` incluye `vision`).

**Descartada:** Heurística por nombre (`llava`, `vl`, `gpt-4o`, etc.). No es obtenerlo del modelo. Descartada: checkbox en Settings (fuera de alcance). Descartada: mandar la imagen y ver si el provider falla (enviaría al modelo algo que RF-12 prohíbe). Descartada: fiarse solo del listado `/v1/models`.

**Riesgo conocido:** Un provider público o uno local que no exponga detalle ni modalidades cae en RF-29 (no enviar imágenes). La consulta de visión sigue limitada a URL permitida por constitución §5.

**RF-14:** La comprobación de envío vacío (RF-06) se aplica **después** de filtrar por visión. Solo imágenes + sin visión → 422, sin mensaje ni filas de adjunto. Imagen + texto (o PDF/txt) + sin visión → el mensaje sigue; la imagen se persiste y no va al modelo.

### D9. Contenido multimodal en el cliente LLM

**Decisión:** Ampliar el cliente OpenAI-compatible para partes de texto e imagen (data o equivalente que el provider acepte). El texto de adjuntos se concatena al contexto del mensaje de usuario de ese turno y de los siguientes, mientras el adjunto exista.

**Por qué:** RF-30 y RF-31. Hoy `content` es solo string.

**Descartada:** Seguir mandando solo texto y “describir” la imagen en local. No es visión. Descartada: un segundo provider solo para visión.

### D10. PDF: dependencia nueva solo para extraer texto

**Decisión:** Añadir una crate de extracción de texto PDF. Sin OCR.

**Por qué:** Constitución §1 permite dependencia nueva si lo existente no basta. El stack no lee PDF.

**Descartada:** Invocar `pdftotext` u otra herramienta externa (no está garantizada en Windows). Descartada: OCR (fuera de alcance). Descartada: mandar el PDF binario al modelo (el spec pide texto extraído).

### D11. Sub-recurso `attachments` con `show` y `destroy`

**Decisión:** Handler `chats/attachments` con esas dos acciones. Sin verbos custom.

**Por qué:** Constitución §3.

**Descartada:** Meter descarga y borrado como métodos extra en `messages` o `chats`.

### D12. Autorización: policy del adjunto vía dueño del chat; 404

**Decisión:** Misma regla que chats y mensajes. Local Owner si `AUTH_REQUIRED=false`. Login si `true`.

**Por qué:** Constitución §4 y §5; RF-21–RF-23.

**Descartada:** 403 en recurso ajeno. Filtraría existencia.

### D13. Detección de tipo

**Decisión:** Imágenes y PDF: contenido real (firma), no el nombre. Texto plano (txt, md, csv, json y código fuente por extensión cerrada): extensión, porque no hay firma. BMP u otros tipos: no admitidos aunque el framework los considere `image`.

**Por qué:** RF-07–RF-09 y docs de validación de archivos.

**Descartada:** Aceptar cualquier `image` del framework (incluye BMP). Descartada: confiar en el MIME del navegador.

### D14. Título del chat en el primer mensaje solo con adjuntos

**Decisión:** Si no hay texto, el título automático usa el nombre visible del primer adjunto aceptado (recortado como hoy a 60 caracteres).

**Por qué:** Hoy el título sale del texto; un mensaje solo con archivos dejaría “New chat”.

**Descartada:** Dejar “New chat”. Descartada: concatenar todos los nombres.

### D15. Aviso de omitidos en el propio flujo de envío

**Decisión:** El servidor devuelve la lista de archivos no enviados al modelo y el motivo de alto nivel. La UI la muestra en español (RF-13, RF-26).

**Por qué:** El envío actual es `fetch` + SSE, no un redirect Inertia.

**Descartada:** Solo flash de sesión. El Show no recarga por Inertia en el POST del mensaje.

## Estrategia de tests

Puerta: `cargo test` y `npm run types:check` en verde. Además constitución §7: `cargo clippy --all-targets`, `cargo fmt`, `npm run check`. UI en navegador.

Fakes: `storage::fake` para el disco; `client::fake` para el provider (completions y consulta de modelo). Base de datos real de test. Sin tests del framework.

Archivo principal: `tests/attachments.rs`. Ajustes en `tests/chats.rs`, `tests/providers.rs`, `tests/auth_toggle.rs`.

### Casos automatizados

| Caso | Qué se afirma | RF |
|------|----------------|----|
| Envío con imagen y modelo con visión | El fake del provider recibe parte de imagen; hay fila `attachments` y archivo en disco fake. | RF-04, RF-10, RF-16, RF-30 |
| Envío con `.txt` o PDF con texto | El fake recibe el texto extraído completo, también si supera 32 000 caracteres. | RF-11, RF-31, RF-35 |
| Texto escrito > 32 000 | 422; no se llama al modelo. | RF-34 |
| Solo adjuntos, sin texto | Se crea mensaje de usuario y stream. | RF-05 |
| Sin texto y sin adjuntos usables | No se crea mensaje; no se llama al modelo. | RF-06, RF-14 |
| Archivo > 20 MiB mezclado con uno válido | El grande no va al modelo; el válido sí; hay aviso. | RF-03, RF-12, RF-13 |
| Tipo no admitido mezclado con válido | Igual que arriba. | RF-07–RF-09, RF-12, RF-13 |
| PDF sin texto extraíble | No va al modelo; aviso. | RF-09, RF-12 |
| 11 archivos en el POST | Solo 10 se aceptan; aviso de límite. | RF-02, RF-33 |
| Modelo sin visión o visión no obtenible | La petición no lleva imágenes; aviso. | RF-15, RF-27, RF-29 |
| Turno posterior | El historial reenvía texto/imagen de adjuntos aún existentes. | RF-11, RF-28 |
| Borrar adjunto | Desaparece fila y archivo; el siguiente POST al modelo no incluye ese contenido. | RF-19 |
| Borrar chat | Adjuntos inaccesibles; archivos fuera del disco fake. | RF-20 |
| Show Inertia | Props con metadatos de adjuntos; sin `storage_path` ni texto extraído ni `api_key`. | RF-17, RF-24 |
| Descarga del dueño | 200 y bytes. | RF-18 |
| Otro usuario (`AUTH_REQUIRED=true`) | show/destroy de adjunto ajeno → 404. | RF-22, RF-23 |
| Discovery | Respuesta de modelos puede incluir visión por modelo; si el listado no la trae, el detalle local la rellena; URL no local sigue rechazada. | RF-32, RF-36, constitución §5 |
| Visión Ollama por detalle | Lista `capabilities` con `vision` → se envía imagen; sin `vision` → no se envía. Nombre con o sin `:latest` empareja. | RF-27, RF-32, RF-36 |

### Fuera de tests automáticos (revisión en navegador)

Criterio 14 del spec: selector, aviso al pasar de 10, avisos de omitidos, previsualización de imagen, borrado de adjunto, escritorio y layout móvil. Constitución §7.

No se exige que la respuesta del modelo “demuestre” haber visto el archivo: se afirma que la petición al provider lo incluye. Eso evita un criterio no determinista.

### Orden de implementación sugerido

1. Migración, modelo, policy, factory, disco.
2. Clasificación y extracción (sin LLM).
3. `store` de mensajes multipart + filtro + persistencia.
4. Cliente LLM multimodal + consulta de visión.
5. `show`/`destroy` de adjuntos y limpieza al borrar chat.
6. UI compositor, historial, avisos.
7. Tests y verificación en navegador.

Cada paso termina con `cargo test` y `npm run types:check` en verde.

## RF → parte del plan

| RF | Dónde se cubre |
|----|----------------|
| RF-01 | Composer, `messages::store` |
| RF-02 | Composer, `messages::store`, D3 |
| RF-33 | Composer, `messages::store`, D3 |
| RF-03 | `accept_attachments`, D4 |
| RF-34 | `messages::store`, Composer |
| RF-35 | `send_message`, D7 |
| RF-04 | `messages::store`, `send_message` |
| RF-05 | `messages::store`, `send_message` |
| RF-06 | `messages::store` |
| RF-07 | `accept_attachments`, D13 |
| RF-08 | `accept_attachments`, D13 |
| RF-09 | `accept_attachments`, servicio PDF, D10 |
| RF-10 | `send_message`, cliente LLM, D9 |
| RF-11 | `send_message`, D7 |
| RF-12 | `accept_attachments`, D2 |
| RF-13 | `accept_attachments`, Show, D15 |
| RF-14 | `messages::store`, `send_message` |
| RF-15 | `send_message`, D8 |
| RF-27 | servicio LLM, providers discovery, D8 |
| RF-28 | `send_message`, D8 |
| RF-29 | servicio LLM, D8 |
| RF-30 | cliente LLM, D9 |
| RF-31 | `send_message`, cliente LLM, D7 |
| RF-32 | `providers` discovery, modelo Provider, D8 |
| RF-36 | `model_vision`, discovery, D8 |
| RF-16 | modelo Attachment, disco, D5 |
| RF-17 | `chats::show`, MessageList |
| RF-18 | `attachments::show` |
| RF-19 | `attachments::destroy`, `send_message` |
| RF-20 | `chats::destroy`, cascade |
| RF-21 | modelo y policy Attachment |
| RF-22 | policy, D12 |
| RF-23 | middleware actual + `current_owner` |
| RF-24 | props Show, disco privado, D5 |
| RF-25 | Composer |
| RF-26 | Composer, MessageList, avisos |

## Fuera de este plan

Lo marcado fuera de alcance en el spec: RAG, tools, MCP, OCR, Office, audio/vídeo, interruptor manual de visión, companion.

No se implementa nada en este documento: solo el plan.
