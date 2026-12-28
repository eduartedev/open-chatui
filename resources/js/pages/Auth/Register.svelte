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
            <h1 class="text-2xl font-semibold tracking-tight">Crear cuenta</h1>
            <p class="text-sm text-[var(--color-ink-muted)]">Empieza a chatear en minutos</p>
        </div>

        <Form action="/register" method="post" class="space-y-4">
            {#snippet children({ errors, processing })}
                <div class="space-y-1.5">
                    <label for="name" class="block text-sm font-medium">Nombre</label>
                    <input
                        id="name"
                        name="name"
                        type="text"
                        autocomplete="name"
                        required
                        class="w-full rounded-lg border border-[var(--color-border)] bg-[var(--color-panel)] px-3 py-2 text-sm"
                    />
                    {#if errors.name}
                        <p class="text-sm text-red-600">{errors.name}</p>
                    {/if}
                </div>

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
                        autocomplete="new-password"
                        required
                        class="w-full rounded-lg border border-[var(--color-border)] bg-[var(--color-panel)] px-3 py-2 text-sm"
                    />
                    {#if errors.password}
                        <p class="text-sm text-red-600">{errors.password}</p>
                    {/if}
                </div>

                <div class="space-y-1.5">
                    <label for="password_confirmation" class="block text-sm font-medium">Confirmar contraseña</label>
                    <input
                        id="password_confirmation"
                        name="password_confirmation"
                        type="password"
                        autocomplete="new-password"
                        required
                        class="w-full rounded-lg border border-[var(--color-border)] bg-[var(--color-panel)] px-3 py-2 text-sm"
                    />
                </div>

                <button
                    type="submit"
                    disabled={processing}
                    class="w-full rounded-lg bg-[var(--color-accent)] px-3 py-2 text-sm font-medium text-[var(--color-accent-ink)] disabled:opacity-60"
                >
                    {processing ? 'Creando…' : 'Crear cuenta'}
                </button>
            {/snippet}
        </Form>

        <p class="text-center text-sm text-[var(--color-ink-muted)]">
            ¿Ya tienes cuenta?
            <Link href="/login" class="font-medium text-[var(--color-ink)] underline underline-offset-4"
                >Inicia sesión</Link
            >
        </p>
    </main>
</div>