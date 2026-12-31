# Spec 001 — Adjuntos en el chat

## Resumen

Permitir subir archivos adjuntos a los mensajes del chat de forma que el modelo de lenguaje pueda utilizarlos (visión en imágenes, contexto en texto y PDF), conservarlos en el historial, descargarlos o borrarlos de forma individual, y retirarlos del contexto que recibe el modelo cuando el usuario los elimina.

Un archivo que no cumple las reglas de este spec **no se envía al modelo**. La capacidad de visión **se obtiene del modelo** del chat. Una imagen que cumple tipo y tamaño **sí se guarda** en el historial aunque el modelo no admita visión; en ese caso no viaja en la petición al proveedor.

## Contexto y por qué

Hoy la conversación solo transporta texto plano hasta el proveedor OpenAI-compatible. El usuario no puede aportar evidencia visual, documentos ni archivos de referencia sin copiar y pegar manualmente, lo que pierde formato, es lento y no escala con PDFs o imágenes.

Los adjuntos cierran esa brecha para uso local: preguntar sobre una captura, un log, un contrato en PDF o un fragmento de código en archivo, con trazabilidad en el historial del chat. La decisión de producto prioriza **utilidad del modelo** (no solo almacenamiento decorativo), **límites claros** (cantidad y tamaño) para proteger el equipo del usuario, y **propiedad y aislamiento** alineados con la constitución del proyecto (dueño del chat, 404 frente a recursos ajenos).

Enviar al modelo un archivo que no cumple (tipo, tamaño, PDF sin texto, o imagen cuando el modelo no tiene visión) produciría errores del proveedor, respuestas inútiles o contexto corrupto. Por eso el incumplimiento se corta **antes** de la petición al modelo.

La visión no puede asumirse por un valor fijo del provider: cada modelo del mismo endpoint puede aceptarla o no. Hay que preguntárselo al modelo. El listado de modelos de un provider local suele devolver solo identificadores, sin visión. Ollama sí declara las capacidades de ese modelo (incluida la visión) en el detalle del modelo. Strata declara las modalidades de entrada del modelo cargado. Si el sistema solo lee el listado de nombres, un modelo con visión (por ejemplo `abliterant/qwen3.5-rana`) queda como “sin visión” aunque el detalle del modelo diga lo contrario. Sin consultar esa señal real, RF-10 no se cumple.

## Alcance de este spec

- Adjuntar archivos al enviar un mensaje en un chat existente.
- Tipos admitidos: imágenes PNG, JPEG, WebP y GIF; archivos de texto plano (incluidos Markdown, CSV, JSON y código fuente legible como texto); PDF con texto extraíble.
- Límites: hasta 10 archivos por mensaje; 20 MiB binarios por archivo (20 × 1024 × 1024 bytes). Si se eligen más de 10, solo se agregan 10 y se notifica el exceso.
- El texto escrito en el mensaje sigue topado a 32 000 caracteres. El texto de adjuntos se envía completo al modelo aunque supere ese tope.
- Archivo que no cumple: no se envía al modelo; se avisa; el resto válido sí puede enviarse.
- Visión: capacidad obtenida del modelo del chat (detalle o modalidades que el provider local exponga de ese modelo, no solo el listado de nombres). Si no hay visión, o no se puede obtener, las imágenes no se envían al modelo.
- Identidad del modelo local: el mismo modelo puede aparecer con o sin el sufijo `:latest`; ambos nombres cuentan como el mismo modelo.
- Ampliar el stack para consultar la visión del modelo y para enviar imágenes en la petición de chat.
- Persistencia en historial, descarga y borrado individual del adjunto, con efecto en el contexto del modelo en mensajes posteriores. Una imagen válida se persiste aunque no se envíe al modelo por falta de visión.
- Mensaje permitido solo con adjuntos (sin texto obligatorio).

## Capacidades que este spec exige

Al redactar 1.0–1.2 el stack no consultaba visión ni enviaba imágenes. La implementación debe cubrir lo siguiente. No prescribe APIs concretas: usa la señal que el provider local ya expone de **ese** modelo.

| Capacidad necesaria | Qué debe ocurrir | Por qué importa |
|---------------------|------------------|-----------------|
| Saber si **este** modelo admite visión | Consultar al modelo (o al detalle que el provider local da de ese modelo). El listado de nombres no basta. En Ollama, el detalle del modelo declara si admite visión. En Strata, el modelo cargado declara si acepta imágenes. Si no hay señal, no se envían imágenes. | Un modelo con visión no debe quedar como “sin visión” solo porque el listado omitió el dato. Un modelo sin visión no debe recibir imágenes. |
| Enviar imágenes al modelo | La petición de chat puede llevar partes de imagen cuando el modelo admite visión. | Aunque el archivo se guarde, el modelo no puede verlo si solo se manda texto. |
| Enviar texto de adjuntos como contexto | El historial incorpora el texto de adjuntos de texto y PDF, no solo el texto escrito. | El PDF o el `.txt` no llegan al modelo si no se incorporan a esa petición. |
| No enviar al modelo lo que no cumple | Filtrar adjuntos antes de llamar al proveedor. | Evita errores del proveedor y contexto corrupto. |
| Guardar imagen aunque no haya visión | La imagen válida queda en historial, se puede ver y descargar; no viaja al modelo; hay aviso. | El usuario no pierde el archivo del mensaje. |

Obtener la visión **del modelo** forma parte del alcance, no un extra opcional. No se usa heurística por nombre (`llava`, `vl`, `vision`, etc.) ni un interruptor manual en Settings.

## Requisitos funcionales (EARS)

### Selección y envío

**RF-01 (ubicuo)**  
El sistema deberá permitir al usuario elegir uno o más archivos como adjuntos antes o al enviar un mensaje en la vista de chat.

**RF-02 (ubicuo)**  
El sistema deberá aceptar como máximo diez archivos adjuntos en un mismo envío de mensaje.

**RF-33 (no deseado)**  
Si el usuario elige más de diez archivos, entonces el sistema deberá agregar solo diez y notificar que se excedió el límite de archivos. Los archivos por encima del décimo no deberán formar parte del envío ni enviarse al modelo.

**RF-03 (no deseado)**  
Si un archivo supera 20 MiB binarios (20 × 1024 × 1024 bytes), entonces el sistema deberá tratarlo como archivo que no cumple y no enviarlo al modelo.

**RF-34 (ubicuo)**  
El sistema deberá seguir limitando a 32 000 caracteres el texto escrito por el usuario en el mensaje.

**RF-35 (ubicuo)**  
El sistema deberá enviar al modelo el texto completo de los adjuntos de texto plano y el texto extraído de PDF que cumplen, aunque ese texto supere 32 000 caracteres. Ese tope aplica solo al texto escrito en el mensaje.

**RF-04 (evento)**  
Cuando el usuario envíe un mensaje que incluya al menos texto no vacío o al menos un adjunto que cumple y puede usarse por el modelo, el sistema deberá crear el mensaje del usuario y continuar con la generación de la respuesta del asistente según el flujo actual de streaming.

**RF-05 (evento)**  
Cuando el usuario envíe un mensaje sin texto y solo con adjuntos que cumplen y pueden usarse por el modelo, el sistema deberá crear el mensaje del usuario y continuar con la generación de la respuesta del asistente.

**RF-06 (no deseado)**  
Si el usuario intenta enviar un mensaje sin texto y sin ningún adjunto que cumpla y pueda usarse por el modelo, entonces el sistema deberá rechazar el envío y comunicar que hace falta contenido.

### Tipos de archivo y uso por el modelo

**RF-07 (ubicuo)**  
El sistema deberá admitir adjuntos de imagen en formato PNG, JPEG, WebP y GIF cuando cumplan el límite de tamaño.

**RF-08 (ubicuo)**  
El sistema deberá admitir adjuntos de texto plano legible (incluidos Markdown, CSV, JSON y archivos de código fuente) cuando cumplan el límite de tamaño.

**RF-09 (ubicuo)**  
El sistema deberá admitir adjuntos PDF cuando cumplan el límite de tamaño y sea posible extraer texto del documento.

**RF-10 (evento)**  
Cuando un mensaje del usuario incluya imágenes que cumplen y el modelo del chat admita visión según RF-27, el sistema deberá incorporar esas imágenes en la petición al modelo para que pueda razonar sobre ellas.

**RF-11 (evento)**  
Cuando un mensaje del usuario incluya texto de archivos planos o texto extraído de PDF que cumplen, el sistema deberá incorporar ese contenido como contexto del mensaje hacia el modelo.

**RF-12 (no deseado)**  
Si un adjunto no cumple (tamaño, tipo no admitido, PDF sin texto utilizable, o imagen cuando el modelo no admite visión), entonces el sistema **no deberá enviarlo al modelo**.

**RF-13 (evento)**  
Cuando al menos un adjunto no se envíe al modelo según RF-12 y otros adjuntos o el texto del mensaje permitan continuar, el sistema deberá enviar el mensaje con los adjuntos que sí cumplen y puede usar el modelo, y notificar al usuario qué archivos no se enviaron al modelo y el motivo de alto nivel (tipo, tamaño, PDF sin texto, modelo sin visión).

**RF-14 (no deseado)**  
Si el modelo del chat no admite visión y el mensaje incluye solo imágenes como contenido utilizable, entonces el sistema deberá no enviar esas imágenes al modelo, notificar la limitación y tratar el envío según RF-06.

**RF-15 (estado)**  
Mientras el modelo del chat no admita visión según RF-27, el sistema deberá no incluir imágenes en la petición al modelo aunque estén guardadas en el historial, y deberá informar al usuario cuando intente usar imágenes como único contenido utilizable.

### Visión obtenida del modelo y soporte del stack

**RF-27 (ubicuo)**  
El sistema deberá obtener del **modelo** seleccionado en el chat si ese modelo admite visión. La fuente es la señal que el provider local declara de **ese** modelo (capacidades, modalidades de entrada u otra declaración equivalente del propio modelo). Esa capacidad no deberá asumirse por un valor por defecto del provider, por una declaración manual ajena al modelo, ni por el nombre del modelo.

**RF-28 (evento)**  
Cuando el usuario vaya a enviar un mensaje con imágenes, o cuando un turno posterior deba reutilizar imágenes del historial, el sistema deberá usar la capacidad de visión obtenida del modelo de ese chat para decidir si las imágenes entran en la petición. En un provider local, si se puede consultar de nuevo al modelo, esa consulta en vivo prevalece sobre un valor guardado desactualizado.

**RF-29 (no deseado)**  
Si el sistema no puede obtener del modelo si admite visión, entonces no deberá enviar imágenes a ese modelo y deberá informar al usuario. El listado de nombres sin señal de visión **no** cuenta como haber obtenido la capacidad.

**RF-30 (ubicuo)**  
El sistema deberá poder enviar imágenes al proveedor OpenAI-compatible cuando el modelo admita visión. El cliente actual, que solo transporta texto, deberá ampliarse para que la implementación realice este envío.

**RF-31 (ubicuo)**  
El sistema deberá poder incorporar en la petición al modelo el texto de adjuntos de texto plano y el texto extraído de PDF. El flujo actual, que solo reenvía el texto escrito en el mensaje, deberá ampliarse para que la implementación realice este envío.

**RF-32 (evento)**  
Cuando se listen o descubran modelos de un provider local, el sistema deberá asociar a cada modelo la capacidad de visión obtenida de ese modelo. Si el listado solo trae nombres, deberá consultar el detalle de cada modelo cuando el provider lo exponga, de modo que RF-27 no dependa solo del listado de nombres.

**RF-36 (ubicuo)**  
El sistema deberá tratar como el mismo modelo local dos identificadores que solo difieren por el sufijo `:latest` (por ejemplo `abliterant/qwen3.5-rana` y `abliterant/qwen3.5-rana:latest`). La decisión de visión y el emparejado con el modelo del chat deberán usar esa equivalencia.

### Persistencia e historial

**RF-16 (evento)**  
Cuando un adjunto sea aceptado para un mensaje, el sistema deberá almacenarlo de forma durable asociado a ese mensaje y al chat de su propietario. Una imagen que cumple tipo y tamaño se acepta para historial aunque el modelo no admita visión; en ese caso no se envía al modelo (RF-12, RF-15).

**RF-17 (ubicuo)**  
El sistema deberá mostrar en el historial del chat los adjuntos asociados a cada mensaje del usuario que los tenga.

**RF-18 (ubicuo)**  
El sistema deberá permitir al dueño del chat descargar de nuevo un adjunto persistido desde el historial.

**RF-19 (evento)**  
Cuando el usuario borre un adjunto concreto desde el historial, el sistema deberá eliminarlo de la interfaz de inmediato, borrar su almacenamiento asociado y dejar de incluir su contenido en el contexto enviado al modelo en turnos posteriores. El borrado no deberá dejar el adjunto visible otra vez en el mismo mensaje.

**RF-20 (evento)**  
Cuando el usuario borre un chat, el sistema deberá borrar también todos los adjuntos asociados a los mensajes de ese chat.

### Seguridad y acceso

**RF-21 (ubicuo)**  
El sistema deberá asociar cada adjunto únicamente al chat y al usuario dueño de ese chat.

**RF-22 (no deseado)**  
Si un usuario autenticado solicita ver, descargar o borrar un adjunto de un chat que no le pertenece, entonces el sistema deberá responder como si el recurso no existiera.

**RF-23 (ubicuo)**  
El sistema deberá respetar la política de autenticación vigente de la aplicación (`AUTH_REQUIRED` verdadero o falso): solo quien pueda acceder al chat podrá gestionar sus adjuntos.

**RF-24 (ubicuo)**  
El sistema no deberá exponer rutas internas de almacenamiento, tokens de acceso persistentes ni contenido binario innecesario en las respuestas de página Inertia; la descarga y la previsualización deberán mediarse mediante endpoints autorizados.

### Experiencia de usuario (qué, no cómo)

**RF-25 (evento)**  
Cuando el usuario agregue adjuntos en el compositor, el sistema deberá mostrar una lista legible de archivos seleccionados antes del envío, incluyendo indicación de los que no se enviarán al modelo por tamaño o tipo antes de enviar cuando sea posible detectarlo en cliente.

**RF-26 (ubicuo)**  
El sistema deberá mantener el idioma de la interfaz en español para etiquetas, errores y avisos relacionados con adjuntos, coherente con el resto de la aplicación.

## Fuera de alcance

| Tema | Motivo |
|------|--------|
| RAG, bases de conocimiento, citas y búsqueda semántica | Corresponde a fase de roadmap posterior; este spec es adjunto por mensaje, no indexación. |
| Herramientas (tool loop), búsqueda web, `fetch_url`, MCP y skills | No solicitado; constitución los reserva a pedido explícito. |
| OCR en PDF escaneados o imágenes con texto | Solo PDF con texto extraíble y archivos ya en texto plano. |
| Documentos Office (Word, Excel, PowerPoint) | Tipo no acordado en la primera versión. |
| Audio, vídeo y archivos comprimidos genéricos (ZIP, etc.) | Fuera de tipos admitidos. |
| Edición del contenido extraído antes de enviar | El usuario envía el archivo tal cual; no hay editor intermedio. |
| Reenvío automático de adjuntos del asistente generados por el modelo | Solo adjuntos del usuario en mensajes de usuario. |
| Compartir chats o adjuntos entre usuarios | Un chat pertenece a un usuario. |
| Cuotas globales por disco, retención temporal automática o purga por antigüedad | No definido en producto; solo borrado por adjunto o por chat. |
| Configuración en UI de límites (tamaño, cantidad, tipos) | Valores fijos de este spec. |
| Declarar visión a mano en Settings como sustituto de consultarla al modelo | La fuente de verdad es el modelo (RF-27). |
| Subida por arrastre desde fuentes externas con autenticación previa | Solo selección de archivos local del usuario en el compositor. |
| Companion / notch u otros clientes | Otro proyecto; puede consumir el mismo backend más adelante, no forma parte de este spec. |

## Criterios de finalización

La funcionalidad se considera terminada cuando se cumplan **todas** las comprobaciones siguientes:

1. **Envío mixto:** En un chat cuyo modelo, consultado según RF-27, admite visión, el usuario puede enviar texto más varias imágenes y archivos de texto/PDF que cumplen; la petición al proveedor incluye esas imágenes y ese texto.

2. **Solo adjuntos:** El usuario puede enviar un mensaje sin texto y con uno o más adjuntos que cumplen y puede usar el modelo; el modelo responde sin error de validación vacía.

3. **Límites:** Un archivo mayor de 20 MiB binarios (20 × 1024 × 1024 bytes) no se envía al modelo y el usuario recibe aviso. Si se eligen más de diez archivos, solo se agregan diez y se notifica que se excedió el límite.

4. **Archivo que no cumple:** Un envío con mezcla de archivo que cumple y archivo que no (tipo no permitido, PDF sin texto, archivo demasiado grande, o imagen sin visión) **no incluye en la petición al modelo** los que no cumplen; sí envía los que cumplen; el usuario ve cuáles se omitieron.

5. **Envío vacío:** Un envío sin texto y sin adjuntos que el modelo pueda usar no crea mensaje ni llama al modelo.

6. **Historial:** Los adjuntos aceptados aparecen en el historial del mensaje; el usuario puede descargarlos de nuevo con el mismo nombre o etiqueta visible.

7. **Borrado de adjunto:** Tras borrar un adjunto, desaparece del historial y un turno posterior no incluye ese adjunto en la petición al modelo.

8. **Borrado de chat:** Al borrar el chat, los adjuntos dejan de ser accesibles (descarga y vista devuelven recurso inexistente para ese usuario).

9. **Aislamiento:** Un usuario no dueño no puede ver ni descargar adjuntos de chats ajenos (respuesta de recurso no encontrado, sin filtración de metadatos).

10. **Visión desde el modelo:** La decisión de enviar o no imágenes se basa en la capacidad obtenida del modelo del chat, no en el valor por defecto `vision: false` del provider ni en el nombre del modelo. Si el modelo no admite visión, o no se pudo obtener esa capacidad, las imágenes no viajan en la petición al proveedor. Un modelo Ollama cuyo detalle declara visión (por ejemplo `abliterant/qwen3.5-rana`) se trata como modelo con visión aunque el listado de nombres no lo diga. El nombre con o sin `:latest` cuenta como el mismo modelo.

11. **Stack ampliado:** Tras la implementación, el discovery o la consulta al detalle del modelo permite conocer visión por modelo, y la petición de chat puede llevar imágenes cuando corresponda. El listado de solo nombres deja de ser el techo de esta función.

12. **Tope de texto escrito:** Un mensaje escrito de más de 32 000 caracteres se rechaza como hoy. Un adjunto de texto o PDF cuyo contenido supera 32 000 caracteres sí se envía completo al modelo.

13. **Calidad de proyecto:** `cargo test` y `npm run types:check` en verde; tests automatizados cubren al menos: archivo que no cumple no llega al modelo, persistencia y autorización de adjuntos, envío con adjuntos válidos, exceso de diez archivos, que sin visión (o sin poder obtenerla) las imágenes no se envían al proveedor, y que una declaración de visión del detalle del modelo sí permite enviar la imagen.

14. **Revisión manual de UI:** En navegador, selección de archivos, aviso al pasar de diez archivos, avisos de archivos no enviados al modelo, visualización de imágenes en historial y acción de borrar adjunto son usables en escritorio y en el layout móvil existente.

## Relación con otros documentos

- [docs/CONSTITUTION.md](../../docs/CONSTITUTION.md) — simplicidad, dueño del recurso, tests como puerta; adjuntos pasan de “solo con pedido explícito” a cubiertos por este spec. Si falta una decisión de producto, se pregunta; la fuente de visión quedó fijada: el modelo.
- [README.md](../../README.md) — fase 3 del roadmap (adjuntos, visión, RAG); este spec acota la parte de **adjuntos por mensaje** y visión/contexto inmediato, **sin** RAG ni citas.

## Historial del spec

| Versión | Fecha | Notas |
|---------|-------|-------|
| 1.0 | 2026-12-28 | Spec inicial tras decisiones de producto (modelo usa adjuntos; tipos imagen/texto/PDF; 10×20 MB; envío parcial; historial con descarga y borrado; solo adjuntos permitido; borrado retira contexto del modelo). |
| 1.1 | 2026-12-30 | Archivo que no cumple no se envía al modelo. Visión se obtiene del modelo. Se documenta el hueco del stack (solo texto, discovery solo nombres, `vision` por defecto) para que la implementación lo realice. |
| 1.2 | 2026-12-30 | Más de 10 archivos: se agregan solo 10 y se notifica. Tope de tamaño: 20 MiB binarios. El texto escrito sigue en 32 000 caracteres; el texto de adjuntos se envía completo. |
| 1.3 | 2026-12-31 | Visión: el listado de nombres no basta; hay que leer la señal del modelo (Ollama: capacidades del detalle; Strata: modalidades en listado y en propiedades del modelo). Imagen válida se persiste aunque no haya visión. Equivalencia `:latest`. Consulta en vivo prevalece sobre cache. Borrado quita el adjunto de la UI de inmediato. RF-36. |
