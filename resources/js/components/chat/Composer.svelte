<script lang="ts">
    type Props = {
        disabled?: boolean;
        sending?: boolean;
        onsend: (content: string) => void | Promise<void>;
        onstop?: () => void;
    };

    let { disabled = false, sending = false, onsend, onstop }: Props = $props();
    let content = $state('');
    let textarea = $state<HTMLTextAreaElement | null>(null);

    function resizeTextarea() {
        if (!textarea) {
            return;
        }

        textarea.style.height = 'auto';
        textarea.style.height = `${Math.min(textarea.scrollHeight, 200)}px`;
    }

    async function submit(event: Event) {
        event.preventDefault();
        const trimmed = content.trim();
        if (!trimmed || disabled || sending) {
            return;
        }

        await onsend(trimmed);
        content = '';
        resizeTextarea();
    }

    function onkeydown(event: KeyboardEvent) {
        if (event.key === 'Enter' && !event.shiftKey) {
            event.preventDefault();
            void submit(event);
        }
    }
</script>

<form class="border-t border-[var(--color-border)] bg-[var(--color-panel)] px-4 py-4 md:px-6" onsubmit={submit}>
    <div class="mx-auto flex max-w-3xl gap-3">
        <label class="sr-only" for="chat-message">Mensaje</label>
        <textarea
            id="chat-message"
            rows="2"
            bind:this={textarea}
            bind:value={content}
            oninput={resizeTextarea}
            {onkeydown}
            disabled={disabled || sending}
            placeholder="Escribe un mensaje…"
            aria-label="Mensaje del chat"
            class="min-h-[3rem] max-h-52 flex-1 resize-none rounded-xl border border-[var(--color-border)] bg-[var(--color-surface-muted)] px-3 py-2 text-sm disabled:opacity-60"
        ></textarea>
        <div class="flex shrink-0 flex-col gap-2 self-end">
            {#if sending && onstop}
                <button
                    type="button"
                    class="rounded-xl border border-[var(--color-border)] px-4 py-2 text-sm text-[var(--color-ink-muted)] hover:bg-[var(--color-surface-muted)]"
                    onclick={() => onstop?.()}
                >
                    Detener
                </button>
            {/if}
            <button
                type="submit"
                disabled={disabled || sending || !content.trim()}
                class="rounded-xl bg-[var(--color-accent)] px-4 py-2 text-sm text-[var(--color-accent-ink)] transition hover:opacity-90 disabled:opacity-50"
            >
                Enviar
            </button>
        </div>
    </div>
</form>