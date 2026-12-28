import '../css/app.css';
import { createInertiaApp, router } from '@inertiajs/svelte';

void createInertiaApp({
    serverHead: true,
    progress: {
        color: '#27272a',
    },
});

if (import.meta.env.DEV && typeof document !== 'undefined') {
    document.addEventListener('laravel:restarted', (event) => {
        event.preventDefault();
        router.reload();
    });
}
