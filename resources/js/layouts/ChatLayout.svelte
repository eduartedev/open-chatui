<script lang="ts">
    import { Form, Link, router, usePage } from '@inertiajs/svelte';
    import type { Snippet } from 'svelte';
    import { onMount } from 'svelte';

    import { applyTheme, resolveTheme, toggleTheme } from '../lib/theme';
    import { providerModelNames, type ProviderModel } from '../types/provider';

    type AuthUser = {
        id: number;
        name: string;
        email: string;
    };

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

    type Props = {
        chats: ChatSummary[];
        providers: ProviderSummary[];
        activeChatId?: number | null;
        children: Snippet;
    };

    let { chats, providers, activeChatId = null, children }: Props = $props();

    const page = usePage<{ auth: { user: AuthUser | null } }>();
    const user = $derived(page.props.auth.user);

    let providerId = $state(0);
    let model = $state('strata');
    let sidebarOpen = $state(false);
    let darkMode = $state(false);

    const selectedProvider = $derived(providers.find((provider) => provider.id === providerId));
    const modelOptions = $derived(
        providerModelNames(selectedProvider?.models ?? []).length > 0
            ? providerModelNames(selectedProvider?.models ?? [])
            : [model],
    );

    onMount(() => {
        darkMode = resolveTheme() === 'dark';
        applyTheme(darkMode ? 'dark' : 'light');
    });

    $effect(() => {
        if (!providers.some((provider) => provider.id === providerId)) {
            providerId = providers[0]?.id ?? 0;
        }
    });

    $effect(() => {
        const models = providerModelNames(selectedProvider?.models ?? []);
        if (models.length > 0 && !models.includes(model)) {
            model = models[0];
        }
    });

    function createChat() {
        const selectedProviderId = Number(providerId);
        if (!selectedProviderId || !model) {
            return;
        }

        router.post('/chats', {
            provider_id: selectedProviderId,
            model,
        });
        sidebarOpen = false;
    }

    function switchTheme() {
        darkMode = toggleTheme() === 'dark';
    }
</script>

<div class="flex h-dvh bg-[var(--color-surface)] text-[var(--color-ink)]">
    {#if sidebarOpen}
        <button
            type="button"
            class="fixed inset-0 z-30 bg-black/40 md:hidden"
            aria-label="Cerrar menú"
            onclick={() => {
                sidebarOpen = false;
            }}
        ></button>
    {/if}

    <aside
        class={`fixed z-40 flex h-dvh w-72 shrink-0 flex-col border-r border-[var(--color-border)] bg-[var(--color-surface-muted)] transition-transform md:static md:translate-x-0 ${
            sidebarOpen ? 'translate-x-0' : '-translate-x-full'
        }`}
    >
        <div class="flex items-start justify-between gap-2 border-b border-[var(--color-border)] px-4 py-4">
            <div>
                <p class="text-xs uppercase tracking-[0.2em] text-[var(--color-ink-faint)]">Open ChatUI</p>
                <h1 class="mt-1 text-lg font-semibold">Light</h1>
            </div>
            <button
                type="button"
                class="rounded-lg border border-[var(--color-border)] px-2 py-1 text-xs text-[var(--color-ink-muted)] hover:bg-[var(--color-panel)]"
                onclick={switchTheme}
            >
                {darkMode ? 'Claro' : 'Oscuro'}
            </button>
        </div>

        <div class="space-y-3 border-b border-[var(--color-border)] px-4 py-4">
            {#if providers.length === 0}
                <p class="text-sm text-[var(--color-ink-muted)]">Configura un provider para empezar.</p>
                <Link
                    href="/settings/providers/create"
                    class="inline-flex w-full items-center justify-center rounded-lg bg-[var(--color-accent)] px-3 py-2 text-sm text-[var(--color-accent-ink)]"
                >
                    Añadir provider
                </Link>
            {:else}
                <label class="block space-y-1 text-sm">
                    <span class="text-[var(--color-ink-muted)]">Provider</span>
                    <select
                        class="w-full rounded-lg border border-[var(--color-border)] bg-[var(--color-panel)] px-2 py-1.5"
                        bind:value={providerId}
                    >
                        {#each providers as provider}
                            <option value={provider.id}>{provider.name}</option>
                        {/each}
                    </select>
                </label>

                <label class="block space-y-1 text-sm">
                    <span class="text-[var(--color-ink-muted)]">Modelo</span>
                    <select
                        class="w-full rounded-lg border border-[var(--color-border)] bg-[var(--color-panel)] px-2 py-1.5"
                        bind:value={model}
                    >
                        {#each modelOptions as option}
                            <option value={option}>{option}</option>
                        {/each}
                    </select>
                </label>

                <button
                    type="button"
                    onclick={createChat}
                    class="w-full rounded-lg bg-[var(--color-accent)] px-3 py-2 text-sm text-[var(--color-accent-ink)] transition hover:opacity-90"
                >
                    Nuevo chat
                </button>
            {/if}
        </div>

        <nav class="flex-1 space-y-1 overflow-y-auto px-2 py-3" aria-label="Chats">
            {#each chats as chat}
                <Link
                    href={`/chats/${chat.id}`}
                    class={`block rounded-lg px-3 py-2 text-sm transition ${
                        activeChatId === chat.id
                            ? 'bg-[var(--color-panel)] font-medium text-[var(--color-ink)] shadow-sm'
                            : 'text-[var(--color-ink-muted)] hover:bg-[var(--color-panel)]/70'
                    }`}
                    aria-current={activeChatId === chat.id ? 'page' : undefined}
                    onclick={() => {
                        sidebarOpen = false;
                    }}
                >
                    <span class="line-clamp-1">{chat.title}</span>
                    <span class="mt-0.5 block text-xs text-[var(--color-ink-faint)]">{chat.model}</span>
                </Link>
            {:else}
                <p class="px-3 py-2 text-sm text-[var(--color-ink-muted)]">Sin chats todavía.</p>
            {/each}
        </nav>

        <div class="space-y-2 border-t border-[var(--color-border)] px-4 py-4">
            <Link href="/settings/providers" class="block text-sm text-[var(--color-ink-muted)] hover:text-[var(--color-ink)]">
                Providers
            </Link>
            {#if user}
                <div class="flex items-center justify-between gap-2">
                    <span class="truncate text-xs text-[var(--color-ink-faint)]">{user.name}</span>
                    <Form action="/logout" method="post">
                        {#snippet children({ processing })}
                            <button
                                type="submit"
                                disabled={processing}
                                class="text-xs text-[var(--color-ink-faint)] hover:text-[var(--color-ink)] disabled:opacity-50"
                            >
                                Salir
                            </button>
                        {/snippet}
                    </Form>
                </div>
            {/if}
        </div>
    </aside>

    <main class="flex min-w-0 flex-1 flex-col">
        <div class="flex items-center gap-2 border-b border-[var(--color-border)] bg-[var(--color-panel)] px-4 py-3 md:hidden">
            <button
                type="button"
                class="rounded-lg border border-[var(--color-border)] px-3 py-1.5 text-sm"
                onclick={() => {
                    sidebarOpen = true;
                }}
            >
                Menú
            </button>
        </div>
        {@render children()}
    </main>
</div>