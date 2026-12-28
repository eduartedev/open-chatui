<script lang="ts">
    import { renderSafeMarkdown } from '../../lib/markdown';

    type MessageMeta = {
        reasoning?: string;
    };

    type Message = {
        id: number;
        role: string;
        content: string;
        status: string;
        error?: string | null;
        meta?: MessageMeta;
    };

    type Props = {
        messages: Message[];
        streamingContent?: string;
        streamingReasoning?: string;
        streamingId?: number | null;
        scroller?: HTMLDivElement | null;
    };

    let {
        messages,
        streamingContent = '',
        streamingReasoning = '',
        streamingId = null,
        scroller = $bindable(null),
    }: Props = $props();

    function roleLabel(role: string): string {
        if (role === 'user') {
            return 'Tú';
        }
        if (role === 'assistant') {
            return 'Asistente';
        }
        if (role === 'system') {
            return 'Sistema';
        }
        return role;
    }

    function messageContent(message: Message): string {
        if (streamingId === message.id && streamingContent) {
            return streamingContent;
        }

        return message.content;
    }

    function persistedReasoning(message: Message): string {
        if (streamingId === message.id && streamingReasoning) {
            return streamingReasoning;
        }

        return message.meta?.reasoning ?? '';
    }

    async function copyCode(event: MouseEvent) {
        const target = event.target as HTMLElement;
        if (!target.matches('[data-copy-code]')) {
            return;
        }

        const block = target.closest('.code-block');
        const code = block?.querySelector('code')?.textContent;
        if (!code) {
            return;
        }

        try {
            await navigator.clipboard.writeText(code);
            target.textContent = 'Listo';
            window.setTimeout(() => {
                target.textContent = 'Copiar';
            }, 1500);
        } catch {
            target.textContent = 'Error';
        }
    }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
    bind:this={scroller}
    class="mx-auto flex w-full max-w-3xl flex-1 flex-col gap-4 overflow-y-auto px-4 py-6 md:px-6"
    aria-live="polite"
    aria-relevant="additions text"
    onclick={copyCode}
>
    {#each messages as message (message.id)}
        <article
            class={`rounded-2xl px-4 py-3 text-sm leading-relaxed ${
                message.role === 'user'
                    ? 'ml-4 bg-[var(--color-accent)] text-[var(--color-accent-ink)] md:ml-8'
                    : 'mr-4 border border-[var(--color-border)] bg-[var(--color-panel)] text-[var(--color-ink)] md:mr-8'
            }`}
        >
            <p class="mb-1 text-[11px] uppercase tracking-wide opacity-60">{roleLabel(message.role)}</p>

            {#if persistedReasoning(message)}
                <details
                    class="mb-2 rounded-lg bg-[var(--color-surface)] px-3 py-2 text-xs text-[var(--color-ink-muted)]"
                    open={streamingId === message.id && !streamingContent}
                >
                    <summary class="cursor-pointer select-none">
                        {streamingId === message.id && !streamingContent ? 'Pensando…' : 'Razonamiento'}
                    </summary>
                    <div class="mt-1 whitespace-pre-wrap">{persistedReasoning(message)}</div>
                </details>
            {/if}

            {#if message.role === 'assistant'}
                <div class="markdown">
                    {#if messageContent(message)}
                        {@html renderSafeMarkdown(messageContent(message))}
                    {/if}
                </div>
            {:else}
                <div class="whitespace-pre-wrap">{messageContent(message)}</div>
            {/if}

            {#if message.status === 'streaming' && streamingId !== message.id}
                <p class="mt-2 text-xs text-[var(--color-ink-faint)]">Generando…</p>
            {/if}
            {#if message.status === 'cancelled'}
                <p class="mt-2 text-xs text-[var(--color-ink-faint)]">Generación detenida.</p>
            {/if}
            {#if message.status === 'error'}
                <p class="mt-2 text-xs text-red-600">{message.error ?? 'Error al generar la respuesta'}</p>
            {/if}
        </article>
    {:else}
        <div class="flex flex-1 items-center justify-center text-sm text-[var(--color-ink-muted)]">
            Escribe el primer mensaje para empezar.
        </div>
    {/each}
</div>