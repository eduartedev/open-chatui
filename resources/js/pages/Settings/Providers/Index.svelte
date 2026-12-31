<script lang="ts">
    import { Form, Link, router } from '@inertiajs/svelte';

    import ChatLayout from '../../../layouts/ChatLayout.svelte';
    import { providerModelNames, type ProviderModel } from '../../../types/provider';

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

    type Provider = ProviderSummary & {
        base_url: string;
        driver: string;
    };

    let {
        providers,
        chats,
        sidebar_providers: sidebarProviders,
    }: {
        providers: Provider[];
        chats: ChatSummary[];
        sidebar_providers: ProviderSummary[];
    } = $props();
</script>

<ChatLayout {chats} providers={sidebarProviders} activeChatId={null}>
    <div class="flex-1 overflow-y-auto px-4 py-8 md:px-8">
        <div class="mx-auto max-w-3xl space-y-6">
            <div class="flex flex-wrap items-center justify-between gap-4">
                <div>
                    <h1 class="text-2xl font-semibold">Providers</h1>
                    <p class="mt-1 text-sm text-[var(--color-ink-muted)]">
                        APIs OpenAI-compatible (Ollama, Strata, OpenAI, etc.).
                    </p>
                </div>
                <Link
                    href="/settings/providers/create"
                    class="rounded-lg bg-[var(--color-accent)] px-3 py-2 text-sm text-[var(--color-accent-ink)]"
                >
                    Nuevo
                </Link>
            </div>

            <div class="space-y-3">
                {#each providers as provider}
                    <article class="rounded-xl border border-[var(--color-border)] bg-[var(--color-panel)] p-4">
                        <div class="flex flex-wrap items-start justify-between gap-4">
                            <div>
                                <h2 class="font-medium">{provider.name}</h2>
                                <p class="mt-1 text-sm text-[var(--color-ink-muted)]">{provider.base_url}</p>
                                <p class="mt-2 text-xs text-[var(--color-ink-faint)]">
                                    {provider.driver} · {providerModelNames(provider.models).join(', ') || 'sin modelos'} ·
                                    {provider.enabled ? 'activo' : 'desactivado'}
                                </p>
                            </div>
                            <div class="flex gap-3 text-sm">
                                <Link
                                    href={`/settings/providers/${provider.id}/edit`}
                                    class="text-[var(--color-ink-muted)] hover:text-[var(--color-ink)]"
                                >
                                    Editar
                                </Link>
                                <button
                                    type="button"
                                    class="text-red-600 hover:text-red-700"
                                    onclick={() => {
                                        if (confirm('¿Borrar este provider?')) {
                                            router.delete(`/settings/providers/${provider.id}`);
                                        }
                                    }}
                                >
                                    Borrar
                                </button>
                            </div>
                        </div>
                    </article>
                {:else}
                    <p class="text-sm text-[var(--color-ink-muted)]">
                        No hay providers. Crea uno apuntando a Strata u otra API OpenAI-compatible.
                    </p>
                {/each}
            </div>
        </div>
    </div>
</ChatLayout>