# Constitución — open-chatui-light

Principios innegociables. Toda spec, plan y tarea debe cumplirlos.

1.- **Simplicidad primero:** Laravel for Rust, Inertia v3, Svelte 5, TypeScript, Tailwind 4 y SQLite. El cambio mínimo que cierra el pedido. Sin repositorios, wrappers ni dependencias nuevas si lo existente basta.

2.- **Docs del framework mandan:** las APIs salen solo de la documentación Markdown de la versión `laravel-rust` instalada. Si falta una decisión de producto, se detiene el trabajo y se pregunta.

3.- **Capas finas:** handlers CRUD por recurso; factory y policy junto al modelo. Chat y cliente LLM viven en `src/actions/` y `src/services/`. Las páginas Svelte son interfaz.

4.- **Secretos y dueño:** `api_key` cifrada (`Encrypted`, `#[serde(skip)]`); nunca en props Inertia, JSON ni logs. Recurso ajeno responde 404.

5.- **Uso local:** discovery de modelos solo `http`/`https` a loopback o red privada. `AUTH_REQUIRED=false` usa Local Owner; `true` exige login en chat y settings.

6.- **Tests como puerta:** cada tarea termina con `cargo test` y `npm run types:check` en verde. Prohibido avanzar con tests en rojo.

7.- **Calidad verificable:** `cargo clippy --all-targets`, `cargo fmt` y `npm run check`. Un cambio de UI se verifica en el navegador.

8.- **Alcance actual:** providers OpenAI-compatible, chats y streaming SSE. Adjuntos, tools/web, MCP, skills y companion solo con pedido explícito.

9.- **Idioma:** código e identificadores en inglés; UI, README y esta constitución en español.
