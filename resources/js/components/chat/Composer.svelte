<script lang="ts">
    import {
        MAX_ATTACHMENTS_PER_MESSAGE,
        attachmentChipLabel,
        clientAttachmentIssue,
        isImageAttachmentName,
        issueLabel,
        type ClientAttachmentIssue,
    } from '../../lib/attachments';

    import type { ComposerSendPayload } from '../../types/chat';

    type PendingFile = {
        key: string;
        file: File;
        issue: ClientAttachmentIssue | null;
        previewUrl: string | null;
    };

    type Props = {
        disabled?: boolean;
        sending?: boolean;
        onsend: (payload: ComposerSendPayload) => void | Promise<void>;
        onstop?: () => void;
    };

    let { disabled = false, sending = false, onsend, onstop }: Props = $props();
    let content = $state('');
    let textarea = $state<HTMLTextAreaElement | null>(null);
    let fileInput = $state<HTMLInputElement | null>(null);
    let pendingFiles = $state<PendingFile[]>([]);
    let fileLimitWarning = $state(false);

    const sendableFiles = $derived(pendingFiles.filter((entry) => entry.issue === null).map((entry) => entry.file));

    const canSend = $derived(
        !disabled && !sending && (content.trim().length > 0 || sendableFiles.length > 0),
    );

    function previewUrlForFile(file: File): string | null {
        if (!isImageAttachmentName(file.name)) {
            return null;
        }
        return URL.createObjectURL(file);
    }

    function revokePreviewUrls(entries: PendingFile[]) {
        for (const entry of entries) {
            if (entry.previewUrl) {
                URL.revokeObjectURL(entry.previewUrl);
            }
        }
    }

    $effect(() => {
        return () => {
            revokePreviewUrls(pendingFiles);
        };
    });

    function resizeTextarea() {
        if (!textarea) {
            return;
        }

        textarea.style.height = 'auto';
        textarea.style.height = `${Math.min(textarea.scrollHeight, 200)}px`;
    }

    function addFiles(incoming: File[]) {
        if (incoming.length === 0) {
            return;
        }

        const merged = [...pendingFiles.map((entry) => entry.file), ...incoming];
        fileLimitWarning = merged.length > MAX_ATTACHMENTS_PER_MESSAGE;
        const capped = merged.slice(0, MAX_ATTACHMENTS_PER_MESSAGE);

        pendingFiles = capped.map((file) => ({
            key: `${file.name}-${file.size}-${file.lastModified}-${crypto.randomUUID()}`,
            file,
            issue: clientAttachmentIssue(file),
            previewUrl: previewUrlForFile(file),
        }));
    }

    function onFilesSelected(event: Event) {
        const input = event.target as HTMLInputElement;
        addFiles(Array.from(input.files ?? []));
        input.value = '';
    }

    function removeFile(key: string) {
        const removed = pendingFiles.find((entry) => entry.key === key);
        if (removed?.previewUrl) {
            URL.revokeObjectURL(removed.previewUrl);
        }
        pendingFiles = pendingFiles.filter((entry) => entry.key !== key);
        if (pendingFiles.length <= MAX_ATTACHMENTS_PER_MESSAGE) {
            fileLimitWarning = false;
        }
    }

    function openFilePicker() {
        fileInput?.click();
    }

    async function submit(event: Event) {
        event.preventDefault();
        if (!canSend) {
            return;
        }

        const payload: ComposerSendPayload = {
            content: content.trim(),
            files: sendableFiles,
        };

        await onsend(payload);
        content = '';
        revokePreviewUrls(pendingFiles);
        pendingFiles = [];
        fileLimitWarning = false;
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
    <div class="mx-auto flex max-w-3xl flex-col gap-3">
        {#if fileLimitWarning}
            <p class="text-xs text-amber-700 dark:text-amber-300" role="status">
                Solo se adjuntan los primeros {MAX_ATTACHMENTS_PER_MESSAGE} archivos por mensaje.
            </p>
        {/if}

        {#if pendingFiles.length > 0}
            <ul
                class="-mx-1 flex gap-2 overflow-x-auto px-1 pb-1"
                aria-label="Archivos adjuntos pendientes"
            >
                {#each pendingFiles as entry (entry.key)}
                    {@const chipTitle = entry.issue
                        ? `${entry.file.name} — ${issueLabel(entry.issue)}`
                        : entry.file.name}
                    <li class="relative shrink-0">
                        <div
                            class={`flex h-16 w-16 items-center justify-center overflow-hidden rounded-xl border bg-[var(--color-surface-muted)] ${
                                entry.issue
                                    ? 'border-red-500 ring-1 ring-red-500/40'
                                    : 'border-[var(--color-border)]'
                            }`}
                            title={chipTitle}
                        >
                            {#if entry.previewUrl}
                                <img
                                    src={entry.previewUrl}
                                    alt=""
                                    class="h-full w-full object-cover"
                                    title={chipTitle}
                                />
                            {:else}
                                <span
                                    class={`select-none text-[10px] font-semibold tracking-wide ${
                                        entry.issue ? 'text-red-600' : 'text-[var(--color-ink-muted)]'
                                    }`}
                                    title={chipTitle}
                                >
                                    {attachmentChipLabel(entry.file.name)}
                                </span>
                            {/if}
                        </div>
                        <button
                            type="button"
                            class="absolute -right-1.5 -top-1.5 flex h-5 w-5 items-center justify-center rounded-full border border-[var(--color-border)] bg-[var(--color-panel)] text-[11px] leading-none text-[var(--color-ink-muted)] shadow-sm hover:bg-[var(--color-surface-muted)] hover:text-[var(--color-ink)]"
                            onclick={() => removeFile(entry.key)}
                            aria-label={`Quitar ${entry.file.name}`}
                            title={`Quitar ${entry.file.name}`}
                        >
                            ×
                        </button>
                        <span class="sr-only">
                            {entry.file.name}
                            {#if entry.issue}
                                — {issueLabel(entry.issue)}
                            {/if}
                        </span>
                    </li>
                {/each}
            </ul>
        {/if}

        <div class="flex gap-3">
            <input
                bind:this={fileInput}
                type="file"
                multiple
                class="sr-only"
                accept=".pdf,.png,.jpg,.jpeg,.webp,.gif,.txt,.md,.csv,.json,.ts,.tsx,.js,.jsx,.py,.rs,.go,.java,.xml,.html,.css,.yaml,.yml,.toml"
                onchange={onFilesSelected}
            />
            <button
                type="button"
                class="mb-1 shrink-0 self-end rounded-xl border border-[var(--color-border)] px-3 py-2 text-sm text-[var(--color-ink-muted)] hover:bg-[var(--color-surface-muted)] disabled:opacity-50"
                disabled={disabled || sending}
                onclick={openFilePicker}
            >
                Adjuntos
            </button>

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
                    disabled={!canSend}
                    class="rounded-xl bg-[var(--color-accent)] px-4 py-2 text-sm text-[var(--color-accent-ink)] transition hover:opacity-90 disabled:opacity-50"
                >
                    Enviar
                </button>
            </div>
        </div>
    </div>
</form>