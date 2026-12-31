<script lang="ts">
    import { router } from '@inertiajs/svelte';

    import ChatLayout from '../../layouts/ChatLayout.svelte';
    import Composer from '../../components/chat/Composer.svelte';
    import MessageList from '../../components/chat/MessageList.svelte';
    import { xsrfToken } from '../../lib/csrf';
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

    let {
        chats,
        providers,
        chat,
        messages: initialMessages,
    }: {
        chats: ChatSummary[];
        providers: ProviderSummary[];
        chat: ChatSummary;
        messages: Message[];
    } = $props();

    let messages = $state<Message[]>([]);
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
        streamingContent = '';
        streamingReasoning = '';
        streamingId = null;
        busy = false;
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

    async function sendMessage(content: string) {
        busy = true;
        streamingContent = '';
        streamingReasoning = '';
        streamingId = null;

        const optimistic: Message = {
            id: Date.now(),
            role: 'user',
            content,
            status: 'complete',
        };
        messages = [...messages, optimistic];

        streamAbort = new AbortController();

        try {
            const response = await fetch(`/chats/${chat.id}/messages`, {
                method: 'POST',
                headers: {
                    'Content-Type': 'application/json',
                    Accept: 'text/event-stream',
                    'X-Requested-With': 'XMLHttpRequest',
                    'X-XSRF-TOKEN': xsrfToken(),
                },
                body: JSON.stringify({ content }),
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

                    let payload: Record<string, unknown>;
                    try {
                        payload = JSON.parse(data);
                    } catch {
                        continue;
                    }

                    if (eventName === 'message') {
                        const id = Number(payload.id);
                        const status = String(payload.status ?? '');
                        if (status === 'streaming') {
                            assembled = '';
                            messages = [
                                ...messages.filter((message) => message.id !== optimistic.id),
                                {
                                    id: optimistic.id,
                                    role: 'user',
                                    content,
                                    status: 'complete',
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
                            const finalContent = String(payload.content ?? assembled);
                            messages = messages.map((message) =>
                                message.id === id
                                    ? { ...message, content: finalContent, status: 'complete' }
                                    : message,
                            );
                            streamingId = null;
                            streamingContent = '';
                            streamingReasoning = '';
                        } else if (status === 'cancelled') {
                            const finalContent = String(payload.content ?? assembled);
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
                                          error: String(payload.error ?? 'Error'),
                                      }
                                    : message,
                            );
                            streamingId = null;
                            streamingContent = '';
                        }
                    }

                    if (eventName === 'reasoning') {
                        streamingId = Number(payload.id);
                        streamingReasoning += String(payload.content ?? '');
                    }

                    if (eventName === 'delta') {
                        const id = Number(payload.id);
                        const delta = String(payload.content ?? '');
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
        <MessageList
            {messages}
            {streamingContent}
            {streamingReasoning}
            {streamingId}
            bind:scroller={listScroller}
        />
        <Composer disabled={busy} sending={busy} onsend={sendMessage} onstop={stopStreaming} />
    </div>
</ChatLayout>