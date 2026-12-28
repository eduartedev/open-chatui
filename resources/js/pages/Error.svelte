<script lang="ts">
    import { Link } from '@inertiajs/svelte';
    import { onMount } from 'svelte';

    import { applyTheme, resolveTheme } from '../lib/theme';

    let { error }: { error: { status: number; message: string } } = $props();

    onMount(() => {
        applyTheme(resolveTheme());
    });
</script>

<div class="flex min-h-dvh items-center justify-center px-6">
    <main class="max-w-md space-y-4 text-center">
        <div class="flex items-center justify-center gap-4 text-[var(--color-ink-muted)]">
            <span class="border-r border-[var(--color-border)] pr-4 text-lg font-medium text-[var(--color-ink)]">
                {error.status}
            </span>
            <p class="text-sm">{error.message}</p>
        </div>
        <Link href="/chats" class="text-sm text-[var(--color-ink)] underline underline-offset-4">Volver a los chats</Link>
    </main>
</div>