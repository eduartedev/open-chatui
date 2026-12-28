# Open ChatUI Light

Clon ligero de Open WebUI con Laravel for Rust, Inertia, Svelte 5 y Tailwind. Pensado para uso local (p. ej. con [Strata](https://github.com/mach10x/strata) u otras APIs OpenAI-compatible).

## Qué incluye

### Fase 1 — Chat base

- Providers OpenAI-compatible (API key cifrada, nunca en props Inertia)
- Chats y mensajes con streaming SSE
- Auth lista pero **desactivada por defecto** (`AUTH_REQUIRED=false` → Local Owner)
- Ganchos: `message.status/meta`, `chat.settings`, `provider.capabilities`, Tool registry vacío

### Fase 2 — UI base

- Markdown sanitizado en respuestas del asistente, bloques con copiar
- Layout móvil (sidebar tipo drawer), tema claro/oscuro
- Detener generación, razonamiento persistido en `message.meta`
- Ajustes del chat: título, modelo, provider, `system_prompt`, `temperature` (enviada al LLM)
- Settings y auth alineados con el shell visual

## Requisitos

- Rust (ver `rust-version` en `Cargo.toml`)
- Node.js + npm
- SQLite (por defecto)

## Arranque

```bash
cp .env.example .env
# genera APP_KEY si hace falta:
cargo run -- key:generate

cargo run -- migrate
cargo run -- db:seed

npm install
npm run dev
```

- `npm run dev` — servidor + Vite (recomendado en Windows; evita el bloqueo del `.exe`)
- `npm run dev:full` — servidor + cola + Vite (un solo rebuild para ambos procesos)
- `npm run dev:queue` — solo la cola, si ya tienes el servidor arriba

Abre `http://127.0.0.1:8000` (recomendado bind localhost).

### Auth

| `AUTH_REQUIRED` | Comportamiento |
|-----------------|----------------|
| `false` (default) | Sin login; usa el usuario sembrado `local@open-chatui.local` |
| `true` | Login/registro obligatorios en rutas de chat |

### Provider Strata (ejemplo)

1. Arranca Strata (suele escuchar en `http://127.0.0.1:8081`, no en 8080 si tienes otro servicio ahí)
2. En la app: **Providers → Nuevo**
   - Base URL: `http://127.0.0.1:8081/v1`

### Ollama

- Base URL: `http://127.0.0.1:11434` o `http://127.0.0.1:11434/v1` (la app normaliza a `/v1`)
- Modelos: el nombre exacto de `ollama list` (por ejemplo `llama3.2`)
- API key: vacío / `none`

## Tests

```bash
cargo test
npm run types:check
cargo clippy --all-targets
npm run check
```

## Roadmap

| Fase | Tema |
|------|------|
| **3** | Adjuntos, visión y RAG (knowledge ligero, citas) |
| **4** | Tool loop, búsqueda web y `fetch_url` (anti-SSRF) |
| **5** | MCP (servidores HTTP/stdio) |
| **6** | Skills (`SKILL.md` por chat) |
| **7** | Pulido de UI con adjuntos, citas, tools y knowledge |
| **8** | Companion/notch (otro proyecto, mismo backend) |

## Licencia

MIT