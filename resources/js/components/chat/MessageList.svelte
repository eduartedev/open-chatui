<script lang="ts">
    import { renderSafeMarkdown } from '../../lib/markdown';
    import { formatByteSize } from '../../lib/attachments';
    import { xsrfToken } from '../../lib/csrf';
    import type { ChatMessage } from '../../types/chat';

    type Props = {
        chatId: number;
        messages: ChatMessage[];
        streamingContent?: string;
        streamingReasoning?: string;
        streamingId?: number | null;
        scroller?: HTMLDivElement | null;
        onAttachmentRemoved?: (messageId: number, attachmentId: number) => void;
    };

    let {
        chatId,
        messages,
        streamingContent = '',
        streamingReasoning = '',
        streamingId = null,
        scroller = $bindable(null),
        onAttachmentRemoved,
    }: Props = $props();

    let deletingId = $state<number | null>(null);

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

    function messageContent(message: ChatMessage): string {
        if (streamingId === message.id && streamingContent) {
            return streamingContent;
        }

        return message.content;
    }

    function persistedReasoning(message: ChatMessage): string {
        if (streamingId === message.id && streamingReasoning) {
            return streamingReasoning;
        }

        return message.meta?.reasoning ?? '';
    }

    function attachmentUrl(attachmentId: number): string {
        return `/chats/${chatId}/attachments/${attachmentId}`;
    }

    async function deleteAttachment(messageId: number, attachmentId: number) {
        if (deletingId !== null) {
            return;
        }

        if (attachmentId < 1) {
            window.alert('El adjunto aún se está guardando. Espera a que termine la respuesta del asistente.');
            return;
        }

        if (!confirm('¿Quitar este adjunto del historial?')) {
            return;
        }

        deletingId = attachmentId;

        try {
            const response = await fetch(attachmentUrl(attachmentId), {
                method: 'DELETE',
                headers: {
                    Accept: 'application/json',
                    'X-Requested-With': 'XMLHttpRequest',
                    'X-XSRF-TOKEN': xsrfToken(),
                },
                credentials: 'same-origin',
            });

            if (response.status !== 204 && !response.ok) {
                throw new Error(`HTTP ${response.status}`);
            }

            onAttachmentRemoved?.(messageId, attachmentId);
        } catch (error) {
            const message = error instanceof Error ? error.message : 'No se pudo quitar el adjunto';
            window.alert(message);
        } finally {
            deletingId = null;
        }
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

            {#if (message.attachments?.length ?? 0) > 0}
                <ul class="mt-3 space-y-2 border-t border-[var(--color-border)]/40 pt-2 text-xs">
                    {#each message.attachments ?? [] as attachment (attachment.id)}
                        <li class="flex flex-wrap items-start justify-between gap-2">
                            <div class="min-w-0 space-y-1">
                                {#if attachment.kind === 'image'}
                                    <a href={attachmentUrl(attachment.id)} target="_blank" rel="noopener noreferrer">
                                        <img
                                            src={attachmentUrl(attachment.id)}
                                            alt={attachment.original_name}
                                            class="max-h-40 max-w-full rounded-lg border border-[var(--color-border)] object-contain"
                                            loading="lazy"
                                        />
                                    </a>
                                {/if}
                                <p class="truncate font-medium">{attachment.original_name}</p>
                                <p class="opacity-70">{formatByteSize(attachment.byte_size)}</p>
                                <a
                                    class="underline opacity-90 hover:opacity-100"
                                    href={attachmentUrl(attachment.id)}
                                    download={attachment.original_name}
                                >
                                    Descargar
                                </a>
                            </div>
                            <button
                                type="button"
                                class="shrink-0 opacity-80 hover:opacity-100 disabled:opacity-40"
                                disabled={deletingId === attachment.id || attachment.id < 1}
                                title={attachment.id < 1
                                    ? 'Espera a que termine de enviarse el mensaje para quitar el adjunto del historial'
                                    : undefined}
                                onclick={() => deleteAttachment(message.id, attachment.id)}
                            >
                                {deletingId === attachment.id ? '…' : 'Quitar'}
                            </button>
                        </li>
                    {/each}
                </ul>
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