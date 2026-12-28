<script lang="ts">
    import { Form, Link } from '@inertiajs/svelte';
    import { onMount } from 'svelte';

    import { applyTheme, resolveTheme, toggleTheme } from '../../lib/theme';

    let darkMode = $state(false);

    onMount(() => {
        darkMode = resolveTheme() === 'dark';
        applyTheme(darkMode ? 'dark' : 'light');
    });

    function switchTheme() {
        darkMode = toggleTheme() === 'dark';
    }
</script>

<div class="relative flex min-h-dvh items-center justify-center px-6">
    <button
        type="button"
        class="absolute right-4 top-4 rounded-lg border border-[var(--color-border)] px-3 py-1.5 text-xs text-[var(--color-ink-muted)]"
        onclick={switchTheme}
    >
        {darkMode ? 'Claro' : 'Oscuro'}
    </button>

    <main class="w-full max-w-sm space-y-8">
        <div class="space-y-2 text-center">
            <h1 class="text-2xl font-semibold tracking-tight">Iniciar sesión</h1>
            <p class="text-sm text-[var(--color-ink-muted)]">Accede a tus chats</p>
        </div>

        <Form action="/login" method="post" class="space-y-4">
            {#snippet children({ errors, processing })}
                <div class="space-y-1.5">
                    <label for="email" class="block text-sm font-medium">Email</label>
                    <input
                        id="email"
                        name="email"
                        type="email"
                        autocomplete="username"
                        required
                        class="w-full rounded-lg border border-[var(--color-border)] bg-[var(--color-panel)] px-3 py-2 text-sm"
                    />
                    {#if errors.email}
                        <p class="text-sm text-red-600">{errors.email}</p>
                    {/if}
                </div>

                <div class="space-y-1.5">
                    <label for="password" class="block text-sm font-medium">Contraseña</label>
                    <input
                        id="password"
                        name="password"
                        type="password"
                        autocomplete="current-password"
                        required
                        class="w-full rounded-lg border border-[var(--color-border)] bg-[var(--color-panel)] px-3 py-2 text-sm"
                    />
                    {#if errors.password}
                        <p class="text-sm text-red-600">{errors.password}</p>
                    {/if}
                </div>

                <label class="flex items-center gap-2 text-sm text-[var(--color-ink-muted)]">
                    <input type="checkbox" name="remember" value="1" />
                    <span>Recordarme</span>
                </label>

                <button
                    type="submit"
                    disabled={processing}
                    class="w-full rounded-lg bg-[var(--color-accent)] px-3 py-2 text-sm font-medium text-[var(--color-accent-ink)] disabled:opacity-60"
                >
                    {processing ? 'Entrando…' : 'Entrar'}
                </button>
            {/snippet}
        </Form>

        <p class="text-center text-sm text-[var(--color-ink-muted)]">
            ¿No tienes cuenta?
            <Link href="/register" class="font-medium text-[var(--color-ink)] underline underline-offset-4">Regístrate</Link>
        </p>
    </main>
</div>