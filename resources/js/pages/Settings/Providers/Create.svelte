<script lang="ts">
    import { Form } from '@inertiajs/svelte';

    import ProviderModelPicker from '../../../components/settings/ProviderModelPicker.svelte';
    import type { ProviderModel } from '../../../types/provider';
    import ChatLayout from '../../../layouts/ChatLayout.svelte';

    type ChatSummary = {
        id: number;
        title: string;
        model: string;
        provider_id: number;
    };

    type ProviderSummary = {
        id: number;
        name: string;
        models: ProviderModel[];
        enabled: boolean;
    };

    let {
        chats,
        sidebar_providers: sidebarProviders,
    }: {
        chats: ChatSummary[];
        sidebar_providers: ProviderSummary[];
    } = $props();

    let baseUrl = $state('http://127.0.0.1:11434');
    let selectedModels = $state<string[]>([]);
</script>

<ChatLayout {chats} providers={sidebarProviders} activeChatId={null}>
    <div class="flex-1 overflow-y-auto px-4 py-8 md:px-8">
        <div class="mx-auto max-w-lg space-y-6">
            <div>
                <h1 class="text-2xl font-semibold">Nuevo provider</h1>
                <p class="mt-1 text-sm text-[var(--color-ink-muted)]">
                    Ollama: http://127.0.0.1:11434 (se añade /v1 solo). Strata: http://127.0.0.1:8081/v1
                </p>
            </div>

            <Form
                action="/settings/providers"
                method="post"
                class="space-y-4 rounded-xl border border-[var(--color-border)] bg-[var(--color-panel)] p-5"
            >
                {#snippet children({ errors, processing })}
                    <label class="block space-y-1 text-sm">
                        <span>Nombre</span>
                        <input
                            name="name"
                            required
                            class="w-full rounded-lg border border-[var(--color-border)] bg-[var(--color-surface-muted)] px-3 py-2"
                            placeholder="Ollama local"
                        />
                        {#if errors.name}<p class="text-red-600">{errors.name}</p>{/if}
                    </label>

                    <label class="block space-y-1 text-sm">
                        <span>Base URL</span>
                        <input
                            name="base_url"
                            required
                            class="w-full rounded-lg border border-[var(--color-border)] bg-[var(--color-surface-muted)] px-3 py-2"
                            placeholder="http://127.0.0.1:11434"
                            value={baseUrl}
                            oninput={(event) => {
                                baseUrl = event.currentTarget.value;
                            }}
                        />
                        {#if errors.base_url}<p class="text-red-600">{errors.base_url}</p>{/if}
                    </label>

                    <label class="block space-y-1 text-sm">
                        <span>API key (opcional, guardar)</span>
                        <input
                            name="api_key"
                            type="password"
                            class="w-full rounded-lg border border-[var(--color-border)] bg-[var(--color-surface-muted)] px-3 py-2"
                            placeholder="vacío en Ollama / Strata local"
                        />
                    </label>

                    <div class="space-y-1 text-sm">
                        <span>Modelos</span>
                        <ProviderModelPicker baseUrl={baseUrl} bind:selectedModels />
                        {#if errors.models}<p class="text-red-600">{errors.models}</p>{/if}
                    </div>

                    <label class="flex items-center gap-2 text-sm">
                        <input type="checkbox" name="enabled" value="1" checked />
                        <span>Activo</span>
                    </label>

                    <button
                        type="submit"
                        disabled={processing || selectedModels.length === 0}
                        class="rounded-lg bg-[var(--color-accent)] px-4 py-2 text-sm text-[var(--color-accent-ink)] disabled:opacity-50"
                    >
                        Guardar
                    </button>
                {/snippet}
            </Form>
        </div>
    </div>
</ChatLayout>