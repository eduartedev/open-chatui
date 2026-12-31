# Open ChatUI Light

Lightweight Open WebUI clone built with Laravel for Rust, Inertia, Svelte 5, TypeScript, and Tailwind. Intended for local use against OpenAI-compatible APIs (e.g. [Strata](https://github.com/mach10x/strata), Ollama).

## Project Layout

- `src/app.rs` — Application configuration (`Application::configure()`), migrations, auth, routing, and middleware.
- `src/routes/` — Route definitions (`web.rs`, `api.rs`, `channels.rs`).
- `src/http/handlers/` — `chats/`, `providers.rs`, `auth/`, `home.rs` (resource-oriented handlers).
- `src/http/middleware/` — `HandleInertiaRequests`, `authenticate_when_required`.
- `src/models/` — `User`, `Provider`, `Chat`, `Message`, `Attachment` (factory and policy in the same file as each model).
- `src/actions/chat/` — Message send, streaming, attachment accept/purge.
- `src/services/llm/` — OpenAI-compatible HTTP client and per-model vision lookup.
- `src/services/attachments/` — Type detection, plain-text read, PDF text extract.
- `src/services/tools/` — Tool registry (empty placeholder for future work).
- `src/support/` — `owner` (Local Owner), `local_llm_url` (normalizes `/v1` on base URLs).
- `specs/` — Product specs (`spec_NNN_<slug>/` with `spec.md`, `plan.md`, `task.md`).
- `docs/CONSTITUTION.md` — Non-negotiable project principles.
- `src/config/` — Application configuration, including `auth.rs` (`AUTH_REQUIRED`).
- `src/console/` — Console commands.
- `src/events/` & `src/listeners/` — Application events and listeners.
- `database/migrations/` — SQL migrations.
- `resources/js/pages/` — Inertia Svelte pages: `Chats/`, `Settings/Providers/`, `Auth/`.
- `resources/js/components/` & `resources/js/layouts/` — Shared UI.
- `tests/` — Feature tests: `chats`, `providers`, `models`, `auth`, `auth_toggle`, `tools`, `welcome`, `api`, `attachments`, `llm_vision`.

## Commands

- First-time setup: `cp .env.example .env`, `cargo run -- key:generate`, `cargo run -- migrate`, `cargo run -- db:seed`, `npm install`.
- Development: `npm run dev` (server + Vite; recommended on Windows). Also `npm run dev:full` (server + queue + Vite), `npm run dev:queue` (queue only).
- Run tests: `cargo test` (filter by name, e.g. `cargo test chats`), `npm run types:check`.
- Run app commands: `cargo run -- <command>` (e.g. `laravel route:list`, `migrate`), or `laravel <command>` if the CLI is installed.
- Lint Rust: `cargo clippy --all-targets`
- Format Rust: `cargo fmt`
- Lint/format frontend: `npm run check` / `npm run check:fix`
- Build frontend assets: `npm run build` (or `npm run build:ssr` for SSR)

## Domain rules

- **Provider API keys** are encrypted at rest (`Encrypted<String>`). Never expose `api_key` in Inertia props or in serialized `Provider` JSON.
- **`AUTH_REQUIRED=false` (default)** — No login; chat routes use the seeded Local Owner (`local@open-chatui.local`) via `current_owner()`. **`AUTH_REQUIRED=true`** — Login/register required on chat routes.
- **Base URLs** — Accept local hosts with or without a `/v1` suffix; normalize with `local_llm_url` before calling the LLM client.
- **Ollama** — Empty API key or `none`; do not send an `Authorization` header.
- **Chat streaming** — Assistant replies use SSE; `POST /chats/{chat}/messages` uses a long request timeout.
- **Adjuntos** — Hasta 10 archivos por mensaje, 20 MiB cada uno. Tipos: PNG/JPEG/WebP/GIF, texto por extensión, PDF con texto. Lo que no cumple no va al modelo. Una imagen válida se guarda en historial aunque el modelo no tenga visión.
- **Visión** — Se obtiene del modelo, no del valor por defecto del provider ni del nombre. En URL local se consulta en vivo. Ollama: `GET /v1/models` suele listar solo nombres; la visión sale del detalle del modelo (`capabilities` como lista que incluye `vision`). Strata: modalidades de entrada del modelo cargado. Si no hay señal, no se envían imágenes. `modelo` y `modelo:latest` son el mismo id. Sin heurística por nombre ni interruptor manual en Settings.
- **Tools / MCP / web / roadmap** — Do not wire full tool execution unless requested; keep `src/services/tools/` as the extension point.

## Specs

Las funciones de producto viven en `specs/`. Toda spec, plan y tarea debe cumplir [docs/CONSTITUTION.md](docs/CONSTITUTION.md).

### Estructura

```text
specs/spec_NNN_<slug>/
  spec.md    # QUÉ y POR QUÉ
  plan.md    # CÓMO (módulos, datos, decisiones)
  task.md    # tareas cortas con dependencias
```

- Carpeta: `spec_` + número de tres dígitos + slug en snake_case (`spec_001_adjuntos_chat`).
- El siguiente spec usa el siguiente número libre. No reutilizar carpetas ni números.
- No crear specs sueltas en la raíz ni mezclar varios productos en la misma carpeta.

### Qué va en cada archivo

| Archivo | Contenido | No incluir |
|---------|-----------|------------|
| `spec.md` | Resumen, alcance, requisitos EARS (`RF-NN`), fuera de alcance, criterios de finalización, historial de versiones. | Código, APIs concretas, nombres de crates. |
| `plan.md` | Módulos, modelo de datos, decisiones con alternativa descartada, estrategia de tests, mapa RF → plan. | Implementación. |
| `task.md` | Fases, tareas de menos de 30 minutos, dependencias, línea **Hecho cuando:**, mapa RF → tareas. Marcar `[x]` solo al cumplir esa línea. | Tareas vagas o sin criterio de cierre. |

Idioma de spec, plan y task: español. Identificadores de código: inglés.

### Flujo

1. Si falta una decisión de producto, parar y preguntar (constitución §2).
2. Escribir `spec.md`. No pasar al plan hasta que el QUÉ esté cerrado.
3. Escribir `plan.md` y después `task.md`.
4. Implementar por fases. Tests primero cuando la tarea lo pida. Al cerrar cada tarea: `cargo test` y `npm run types:check` en verde. Si toca UI, también `npm run check` y revisión en navegador.
5. Si durante la implementación cambia el comportamiento acordado, actualizar `spec.md` en el mismo cambio (y `plan.md` / `task.md` si quedan contradichos). Subir la versión en el historial del spec.
6. Commits solo cuando el usuario lo pida. No incluir `open-chatui/` ni secretos.

### Spec activa

- [specs/spec_001_adjuntos_chat/spec.md](specs/spec_001_adjuntos_chat/spec.md) — adjuntos por mensaje, visión obtenida del modelo, historial, descarga y borrado.

## Conventions

- Check the installed framework docs first. Never guess Laravel for Rust APIs from Laravel PHP or other Rust frameworks—use the `writing-laravel-rust-apps` skill to locate and read the exact Markdown docs for the installed `laravel-rust` version.
- Check sibling files before adding new code and match the application's existing patterns. Be disciplined about creating new folders—organize cleanly by domain, keep a model's factory and policy in the same file as the model, and group small sets of events or listeners together rather than splitting every type into its own file.
- Keep handlers lean and resource-oriented, using standard CRUD actions (`index`, `show`, `create`, `store`, `edit`, `update`, `destroy`). When an operation doesn't fit those verbs, create a focused sub-resource handler module rather than adding custom verb functions to an existing resource.
- Write expressive, direct, idiomatic Rust. Favor clear domain names, short cohesive functions, and shallow structure over layers of indirection (no speculative repositories or abstract wrappers). Use comments sparingly—only for a non-obvious *why*, never to narrate what the code does.
- Keep tests straightforward and focused on app behavior. Write HTTP feature tests (`app.get`, `app.post`, etc.) with subsystem fakes (`queue::fake`, `mail::fake`, etc.), and test jobs, listeners, and scheduled logic directly in their own test files. Verify changes with real tests rather than throwaway scripts, and do not test framework behavior itself.

## Skills

Load the relevant skill under `.agents/skills/` when working on these areas:

- `writing-laravel-rust-apps` — Locating version-matched framework docs, application structure, resource handlers, action functions, and Rust style.
- `database-and-models` — Models, typed queries, relationships, forward-only migrations, schema builder, and factories.
- `validation-and-input` — Typed request bodies (`Valid<T>`), query structs (`Query<T>`), authorization hooks, and custom rules.
- `auth-and-authorization` — Session/request authentication, auth pages, `#[policy]` structs, and permission checks.
- `queues-and-workflows` — Queued jobs, durable workflows, events, listeners, and scheduled tasks.
- `testing-laravel-rust-apps` — Writing feature tests, database/factory/seeder setup, faking subsystems, and testing jobs and scheduled code directly.
- `inertia-frontend` — Building Inertia v3 + Svelte + TypeScript pages, forms, shared props, and Vite Plus assets.
- `upgrading-laravel-rust` — Upgrading `laravel-rust` to the latest release and applying applicable changes from the bundled `docs/upgrade.md`.