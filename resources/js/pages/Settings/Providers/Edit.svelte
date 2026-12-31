<script lang="ts">
    import { Form } from '@inertiajs/svelte';

    import ProviderModelPicker from '../../../components/settings/ProviderModelPicker.svelte';
    import { providerModelNames, type ProviderModel } from '../../../types/provider';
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

    type Provider = {
        id: number;
        name: string;
        base_url: string;
        models: ProviderModel[];
        enabled: boolean;
    };

    let {
        provider,
        chats,
        sidebar_providers: sidebarProviders,
    }: {
        provider: Provider;
        chats: ChatSummary[];
        sidebar_providers: ProviderSummary[];
    } = $props();

    let baseUrl = $state(provider.base_url);
    let selectedModels = $state<string[]>(providerModelNames(provider.models));

    $effect(() => {
        baseUrl = provider.base_url;
        selectedModels = providerModelNames(provider.models);
    });
</script>

<ChatLayout {chats} providers={sidebarProviders} activeChatId={null}>
    <div class="flex-1 overflow-y-auto px-4 py-8 md:px-8">
        <div class="mx-auto max-w-lg space-y-6">
            <div>
                <h1 class="text-2xl font-semibold">Editar provider</h1>
            </div>

            <Form
                action={`/settings/providers/${provider.id}`}
                method="put"
                class="space-y-4 rounded-xl border border-[var(--color-border)] bg-[var(--color-panel)] p-5"
            >
                {#snippet children({ errors, processing })}
                    <label class="block space-y-1 text-sm">
                        <span>Nombre</span>
                        <input
                            name="name"
                            required
                            class="w-full rounded-lg border border-[var(--color-border)] bg-[var(--color-surface-muted)] px-3 py-2"
                            value={provider.name}
                        />
                        {#if errors.name}<p class="text-red-600">{errors.name}</p>{/if}
                    </label>

                    <label class="block space-y-1 text-sm">
                        <span>Base URL</span>
                        <input
                            name="base_url"
                            required
                            class="w-full rounded-lg border border-[var(--color-border)] bg-[var(--color-surface-muted)] px-3 py-2"
                            placeholder="http://127.0.0.1:11434 o …/v1"
                            value={baseUrl}
                            oninput={(event) => {
                                baseUrl = event.currentTarget.value;
                            }}
                        />
                        {#if errors.base_url}<p class="text-red-600">{errors.base_url}</p>{/if}
                    </label>

                    <label class="block space-y-1 text-sm">
                        <span>API key (dejar vacío para no cambiar)</span>
                        <input
                            name="api_key"
                            type="password"
                            class="w-full rounded-lg border border-[var(--color-border)] bg-[var(--color-surface-muted)] px-3 py-2"
                        />
                    </label>

                    <div class="space-y-1 text-sm">
                        <span>Modelos</span>
                        <ProviderModelPicker
                            baseUrl={baseUrl}
                            providerId={provider.id}
                            bind:selectedModels
                            showApiKeyField={false}
                        />
                        {#if errors.models}<p class="text-red-600">{errors.models}</p>{/if}
                    </div>

                    <label class="flex items-center gap-2 text-sm">
                        <input type="checkbox" name="enabled" value="1" checked={provider.enabled} />
                        <span>Activo</span>
                    </label>

                    <button
                        type="submit"
                        disabled={processing || selectedModels.length === 0}
                        class="rounded-lg bg-[var(--color-accent)] px-4 py-2 text-sm text-[var(--color-accent-ink)] disabled:opacity-50"
                    >
                        Guardar cambios
                    </button>
                {/snippet}
            </Form>
        </div>
    </div>
</ChatLayout>