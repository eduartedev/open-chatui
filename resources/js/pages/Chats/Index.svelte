<script lang="ts">
    import ChatLayout from '../../layouts/ChatLayout.svelte';
    import type { ProviderModel } from '../../types/provider';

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
        providers,
    }: {
        chats: ChatSummary[];
        providers: ProviderSummary[];
    } = $props();
</script>

<ChatLayout {chats} {providers} activeChatId={null}>
    <div class="flex flex-1 items-center justify-center px-6">
        <div class="max-w-md text-center">
            <h2 class="text-2xl font-semibold tracking-tight">Elige o crea un chat</h2>
            <p class="mt-2 text-sm text-[var(--color-ink-muted)]">
                Usa la barra lateral para empezar una conversación con tu provider local (por ejemplo Strata).
            </p>
        </div>
    </div>
</ChatLayout>
