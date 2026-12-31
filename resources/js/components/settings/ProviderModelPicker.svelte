<script lang="ts">
    import { xsrfToken } from '../../lib/csrf';
    import type { ProviderModel } from '../../types/provider';

    type Props = {
        baseUrl: string;
        selectedModels?: string[];
        providerId?: number | null;
        showApiKeyField?: boolean;
    };

    let {
        baseUrl,
        selectedModels = $bindable<string[]>([]),
        providerId = null,
        showApiKeyField = true,
    }: Props = $props();

    let apiKey = $state('');
    let available = $state<ProviderModel[]>([]);
    let loading = $state(false);
    let error = $state('');

    const hiddenValue = $derived(selectedModels.join(', '));

    function toggle(model: string) {
        if (selectedModels.includes(model)) {
            selectedModels = selectedModels.filter((entry) => entry !== model);
        } else {
            selectedModels = [...selectedModels, model];
        }
    }

    async function discover() {
        loading = true;
        error = '';
        try {
            const response = await fetch('/settings/providers/discover-models', {
                method: 'POST',
                headers: {
                    'Content-Type': 'application/json',
                    Accept: 'application/json',
                    'X-Requested-With': 'XMLHttpRequest',
                    'X-XSRF-TOKEN': xsrfToken(),
                },
                credentials: 'same-origin',
                body: JSON.stringify({
                    base_url: baseUrl,
                    api_key: apiKey || null,
                    provider_id: providerId,
                }),
            });

            const payload = (await response.json()) as {
                models?: ProviderModel[];
                errors?: Record<string, string[]>;
                message?: string;
            };

            if (!response.ok) {
                const fieldError = payload.errors?.base_url?.[0];
                throw new Error(fieldError ?? payload.message ?? `HTTP ${response.status}`);
            }

            available = payload.models ?? [];
            if (available.length === 0) {
                error = 'No se encontraron modelos en ese servidor.';
            }
        } catch (caught) {
            error = caught instanceof Error ? caught.message : 'No se pudo listar modelos';
            available = [];
        } finally {
            loading = false;
        }
    }
</script>

<div class="space-y-2 text-sm">
    <div class="flex flex-wrap items-center gap-2">
        <button
            type="button"
            class="rounded-lg border border-zinc-300 bg-white px-3 py-2 text-sm hover:bg-zinc-50 disabled:opacity-50"
            disabled={loading || !baseUrl.trim()}
            onclick={discover}
        >
            {loading ? 'Buscando…' : 'Listar modelos del servidor'}
        </button>
        {#if selectedModels.length > 0}
            <span class="text-zinc-500">{selectedModels.length} seleccionado(s)</span>
        {/if}
    </div>

    {#if showApiKeyField}
        <label class="block space-y-1">
            <span class="text-zinc-600">API key para listar (solo si hace falta)</span>
            <input
                type="password"
                bind:value={apiKey}
                class="w-full rounded-lg border border-zinc-300 px-3 py-2"
                placeholder="vacía en Ollama local"
            />
        </label>
    {/if}

    {#if error}
        <p class="text-red-600">{error}</p>
    {/if}

    <input type="hidden" name="models" value={hiddenValue} />

    {#if available.length > 0}
        <fieldset class="max-h-64 space-y-2 overflow-y-auto rounded-lg border border-zinc-200 p-3">
            <legend class="px-1 text-xs uppercase tracking-wide text-zinc-500">Elige modelos</legend>
            {#each available as entry (entry.name)}
                <label class="flex cursor-pointer items-center gap-2 rounded-md px-1 py-0.5 hover:bg-zinc-50">
                    <input
                        type="checkbox"
                        checked={selectedModels.includes(entry.name)}
                        onchange={() => toggle(entry.name)}
                    />
                    <span class="font-mono text-xs">
                        {entry.name}
                        {#if entry.vision === true}
                            <span class="text-zinc-500"> · visión</span>
                        {/if}
                    </span>
                </label>
            {/each}
        </fieldset>
    {:else if selectedModels.length > 0}
        <p class="text-zinc-500">
            Guardados: <span class="font-mono text-xs">{selectedModels.join(', ')}</span>. Pulsa listar
            para actualizar la lista.
        </p>
    {/if}
</div>