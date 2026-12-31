<script lang="ts">
    import { router } from '@inertiajs/svelte';

    import ChatLayout from '../../layouts/ChatLayout.svelte';
    import Composer from '../../components/chat/Composer.svelte';
    import MessageList from '../../components/chat/MessageList.svelte';
    import { omittedReasonLabel } from '../../lib/attachments';
    import { xsrfToken } from '../../lib/csrf';
    import type { AttachmentNotice, AttachmentSummary, ChatMessage, ComposerSendPayload } from '../../types/chat';
    import { providerModelNames, type ProviderModel } from '../../types/provider';

    type ChatSettings = {
        system_prompt?: string | null;
        temperature?: number | null;
    };

    type ChatSummary = {
        id: number;
        title: string;
        model: string;
        provider_id: number;
        settings?: ChatSettings;
    };

    type ProviderSummary = {
        id: number;
        name: string;
        models: ProviderModel[];
        enabled: boolean;
    };

    let {
        chats,
        providers,
        chat,
        messages: initialMessages,
    }: {
        chats: ChatSummary[];
        providers: ProviderSummary[];
        chat: ChatSummary;
        messages: ChatMessage[];
    } = $props();

    let messages = $state<ChatMessage[]>([]);
    let attachmentNotices = $state<string[]>([]);
    let streamingContent = $state('');
    let streamingReasoning = $state('');
    let streamingId = $state<number | null>(null);
    let busy = $state(false);
    let settingsOpen = $state(false);
    let listScroller = $state<HTMLDivElement | null>(null);

    let editTitle = $state('');
    let editProviderId = $state(0);
    let editModel = $state('');
    let editSystemPrompt = $state('');
    let editTemperature = $state('');

    let streamAbort: AbortController | null = null;

    const layoutProviders = $derived(providers.filter((provider) => provider.enabled));
    const editProvider = $derived(layoutProviders.find((provider) => provider.id === editProviderId));
    const editModelOptions = $derived(
        providerModelNames(editProvider?.models ?? []).length > 0
            ? providerModelNames(editProvider?.models ?? [])
            : [editModel],
    );

    $effect(() => {
        messages = initialMessages;
    });

    $effect(() => {
        streamingContent = '';
        streamingReasoning = '';
        streamingId = null;
        busy = false;
        attachmentNotices = [];
        editTitle = chat.title;
        editProviderId = chat.provider_id;
        editModel = chat.model;
        editSystemPrompt = chat.settings?.system_prompt ?? '';
        editTemperature =
            chat.settings?.temperature !== null && chat.settings?.temperature !== undefined
                ? String(chat.settings.temperature)
                : '';
    });

    $effect(() => {
        if (!listScroller) {
            return;
        }

        listScroller.scrollTop = listScroller.scrollHeight;
    });

    function stopStreaming() {
        streamAbort?.abort();
        streamAbort = null;
        busy = false;
    }

    function saveSettings() {
        const temperature =
            editTemperature.trim() === '' ? null : Number.parseFloat(editTemperature.trim());

        router.patch(`/chats/${chat.id}`, {
            title: editTitle.trim() || chat.title,
            provider_id: editProviderId,
            model: editModel,
            system_prompt: editSystemPrompt.trim() ? editSystemPrompt.trim() : null,
            temperature: Number.isFinite(temperature) ? temperature : null,
        });

        settingsOpen = false;
    }

    function attachmentKindFromName(name: string): AttachmentSummary['kind'] {
        const extension = name.split('.').pop()?.toLowerCase() ?? '';
        if (extension === 'pdf') {
            return 'pdf';
        }
        if (['png', 'jpg', 'jpeg', 'webp', 'gif'].includes(extension)) {
            return 'image';
        }
        return 'text';
    }

    function noticesFromAttachmentsEvent(payload: Record<string, unknown>): string[] {
        const notices: string[] = [];
        if (payload.file_limit_exceeded === true) {
            notices.push('Solo se procesaron los primeros 10 archivos de este envío.');
        }

        const omitted = payload.omitted;
        if (Array.isArray(omitted)) {
            for (const entry of omitted) {
                if (!entry || typeof entry !== 'object') {
                    continue;
                }
                const row = entry as AttachmentNotice;
                if (typeof row.name === 'string' && typeof row.reason === 'string') {
                    notices.push(`${row.name}: ${omittedReasonLabel(row.reason)}.`);
                }
            }
        }

        return notices;
    }

    function handleAttachmentRemoved(messageId: number, attachmentId: number) {
        messages = messages.map((message) =>
            message.id === messageId
                ? {
                      ...message,
                      attachments: message.attachments?.filter((attachment) => attachment.id !== attachmentId),
                  }
                : message,
        );
    }

    async function sendMessage(outgoing: ComposerSendPayload) {
        busy = true;
        streamingContent = '';
        streamingReasoning = '';
        streamingId = null;
        attachmentNotices = [];

        const optimistic: ChatMessage = {
            id: Date.now(),
            role: 'user',
            content: outgoing.content,
            status: 'complete',
            attachments: outgoing.files.map((file, index) => ({
                id: -(Date.now() + index),
                original_name: file.name,
                kind: attachmentKindFromName(file.name),
                byte_size: file.size,
            })),
        };
        messages = [...messages, optimistic];

        streamAbort = new AbortController();

        const formData = new FormData();
        formData.append('content', outgoing.content);
        for (const file of outgoing.files) {
            formData.append('attachments[]', file);
        }

        try {
            const response = await fetch(`/chats/${chat.id}/messages`, {
                method: 'POST',
                headers: {
                    Accept: 'text/event-stream',
                    'X-Requested-With': 'XMLHttpRequest',
                    'X-XSRF-TOKEN': xsrfToken(),
                },
                body: formData,
                credentials: 'same-origin',
                signal: streamAbort.signal,
            });

            if (!response.ok || !response.body) {
                throw new Error(`HTTP ${response.status}`);
            }

            const reader = response.body.getReader();
            const decoder = new TextDecoder();
            let buffer = '';
            let assembled = '';

            while (true) {
                const { done, value } = await reader.read();
                if (done) {
                    break;
                }

                buffer += decoder.decode(value, { stream: true });
                const chunks = buffer.split('\n\n');
                buffer = chunks.pop() ?? '';

                for (const chunk of chunks) {
                    const lines = chunk.split('\n');
                    let eventName = 'update';
                    let data = '';

                    for (const line of lines) {
                        if (line.startsWith('event:')) {
                            eventName = line.slice(6).trim();
                        } else if (line.startsWith('data:')) {
                            data += line.slice(5).trim();
                        }
                    }

                    if (!data) {
                        continue;
                    }

                    let eventData: Record<string, unknown>;
                    try {
                        eventData = JSON.parse(data);
                    } catch {
                        continue;
                    }

                    if (eventName === 'attachments') {
                        const notices = noticesFromAttachmentsEvent(eventData);
                        if (notices.length > 0) {
                            attachmentNotices = notices;
                        }
                    }

                    if (eventName === 'message') {
                        const id = Number(eventData.id);
                        const status = String(eventData.status ?? '');
                        if (status === 'streaming') {
                            assembled = '';
                            messages = [
                                ...messages.filter((message) => message.id !== optimistic.id),
                                {
                                    id: optimistic.id,
                                    role: 'user',
                                    content: outgoing.content,
                                    status: 'complete',
                                    attachments: optimistic.attachments,
                                },
                                {
                                    id,
                                    role: 'assistant',
                                    content: '',
                                    status: 'streaming',
                                },
                            ];
                            streamingId = id;
                        } else if (status === 'complete') {
                            const finalContent = String(eventData.content ?? assembled);
                            messages = messages.map((message) =>
                                message.id === id
                                    ? { ...message, content: finalContent, status: 'complete' }
                                    : message,
                            );
                            streamingId = null;
                            streamingContent = '';
                            streamingReasoning = '';
                        } else if (status === 'cancelled') {
                            const finalContent = String(eventData.content ?? assembled);
                            messages = messages.map((message) =>
                                message.id === id
                                    ? { ...message, content: finalContent, status: 'cancelled' }
                                    : message,
                            );
                            streamingId = null;
                            streamingContent = '';
                            streamingReasoning = '';
                        } else if (status === 'error') {
                            messages = messages.map((message) =>
                                message.id === id
                                    ? {
                                          ...message,
                                          status: 'error',
                                          error: String(eventData.error ?? 'Error'),
                                      }
                                    : message,
                            );
                            streamingId = null;
                            streamingContent = '';
                        }
                    }

                    if (eventName === 'reasoning') {
                        streamingId = Number(eventData.id);
                        streamingReasoning += String(eventData.content ?? '');
                    }

                    if (eventName === 'delta') {
                        const id = Number(eventData.id);
                        const delta = String(eventData.content ?? '');
                        streamingId = id;
                        assembled += delta;
                        streamingContent = assembled;
                    }
                }
            }

            router.reload({ only: ['chats', 'messages', 'chat'] });
        } catch (error) {
            if (error instanceof DOMException && error.name === 'AbortError') {
                router.reload({ only: ['chats', 'messages', 'chat'] });
                return;
            }

            messages = [
                ...messages.filter((message) => message.id !== optimistic.id),
                optimistic,
                {
                    id: Date.now() + 1,
                    role: 'assistant',
                    content: '',
                    status: 'error',
                    error: error instanceof Error ? error.message : 'Error de red',
                },
            ];
        } finally {
            streamAbort = null;
            busy = false;
        }
    }
</script>

<ChatLayout chats={chats} providers={layoutProviders} activeChatId={chat.id}>
    <header
        class="flex flex-wrap items-start justify-between gap-3 border-b border-[var(--color-border)] bg-[var(--color-panel)] px-4 py-4 md:px-6"
    >
        <div class="min-w-0">
            <h2 class="truncate text-lg font-semibold">{chat.title}</h2>
            <p class="text-xs text-[var(--color-ink-muted)]">{chat.model}</p>
        </div>
        <div class="flex flex-wrap items-center gap-2">
            <button
                type="button"
                class="rounded-lg border border-[var(--color-border)] px-3 py-1.5 text-sm text-[var(--color-ink-muted)] hover:bg-[var(--color-surface-muted)]"
                onclick={() => {
                    settingsOpen = !settingsOpen;
                }}
            >
                Ajustes
            </button>
            <button
                type="button"
                class="text-sm text-red-600 hover:text-red-700"
                onclick={() => {
                    if (confirm('¿Borrar este chat?')) {
                        router.delete(`/chats/${chat.id}`);
                    }
                }}
            >
                Borrar
            </button>
        </div>
    </header>

    {#if settingsOpen}
        <section class="border-b border-[var(--color-border)] bg-[var(--color-surface-muted)] px-4 py-4 md:px-6">
            <div class="mx-auto grid max-w-3xl gap-3 md:grid-cols-2">
                <label class="block space-y-1 text-sm md:col-span-2">
                    <span class="text-[var(--color-ink-muted)]">Título</span>
                    <input
                        class="w-full rounded-lg border border-[var(--color-border)] bg-[var(--color-panel)] px-3 py-2"
                        bind:value={editTitle}
                    />
                </label>
                <label class="block space-y-1 text-sm">
                    <span class="text-[var(--color-ink-muted)]">Provider</span>
                    <select
                        class="w-full rounded-lg border border-[var(--color-border)] bg-[var(--color-panel)] px-3 py-2"
                        bind:value={editProviderId}
                    >
                        {#each layoutProviders as provider}
                            <option value={provider.id}>{provider.name}</option>
                        {/each}
                    </select>
                </label>
                <label class="block space-y-1 text-sm">
                    <span class="text-[var(--color-ink-muted)]">Modelo</span>
                    <select
                        class="w-full rounded-lg border border-[var(--color-border)] bg-[var(--color-panel)] px-3 py-2"
                        bind:value={editModel}
                    >
                        {#each editModelOptions as option}
                            <option value={option}>{option}</option>
                        {/each}
                    </select>
                </label>
                <label class="block space-y-1 text-sm md:col-span-2">
                    <span class="text-[var(--color-ink-muted)]">Instrucciones del sistema</span>
                    <textarea
                        rows="3"
                        class="w-full rounded-lg border border-[var(--color-border)] bg-[var(--color-panel)] px-3 py-2"
                        bind:value={editSystemPrompt}
                        placeholder="Opcional"
                    ></textarea>
                </label>
                <label class="block space-y-1 text-sm">
                    <span class="text-[var(--color-ink-muted)]">Temperature (0–2)</span>
                    <input
                        type="number"
                        min="0"
                        max="2"
                        step="0.1"
                        class="w-full rounded-lg border border-[var(--color-border)] bg-[var(--color-panel)] px-3 py-2"
                        bind:value={editTemperature}
                        placeholder="Por defecto del modelo"
                    />
                </label>
                <div class="flex items-end">
                    <button
                        type="button"
                        class="rounded-lg bg-[var(--color-accent)] px-4 py-2 text-sm text-[var(--color-accent-ink)]"
                        onclick={saveSettings}
                    >
                        Guardar ajustes
                    </button>
                </div>
            </div>
        </section>
    {/if}

    <div class="flex min-h-0 flex-1 flex-col">
        {#if attachmentNotices.length > 0}
            <div
                class="border-t border-amber-200 bg-amber-50 px-4 py-2 text-sm text-amber-900 dark:border-amber-900/40 dark:bg-amber-950/40 dark:text-amber-100 md:px-6"
                role="status"
            >
                <p class="mx-auto max-w-3xl font-medium">Algunos archivos no se enviaron al modelo</p>
                <ul class="mx-auto mt-1 max-w-3xl list-disc pl-5 text-xs">
                    {#each attachmentNotices as notice}
                        <li>{notice}</li>
                    {/each}
                </ul>
            </div>
        {/if}

        <MessageList
            chatId={chat.id}
            {messages}
            {streamingContent}
            {streamingReasoning}
            {streamingId}
            bind:scroller={listScroller}
            onAttachmentRemoved={handleAttachmentRemoved}
        />
        <Composer disabled={busy} sending={busy} onsend={sendMessage} onstop={stopStreaming} />
    </div>
</ChatLayout>