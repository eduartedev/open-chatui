export type ThemeMode = 'light' | 'dark';

const STORAGE_KEY = 'open-chatui-theme';

export function readStoredTheme(): ThemeMode | null {
    if (typeof localStorage === 'undefined') {
        return null;
    }

    const stored = localStorage.getItem(STORAGE_KEY);
    if (stored === 'light' || stored === 'dark') {
        return stored;
    }

    return null;
}

export function systemPrefersDark(): boolean {
    if (typeof window === 'undefined') {
        return false;
    }

    return window.matchMedia('(prefers-color-scheme: dark)').matches;
}

export function resolveTheme(): ThemeMode {
    return readStoredTheme() ?? (systemPrefersDark() ? 'dark' : 'light');
}

export function applyTheme(mode: ThemeMode) {
    if (typeof document === 'undefined') {
        return;
    }

    document.documentElement.classList.toggle('dark', mode === 'dark');
}

export function setTheme(mode: ThemeMode) {
    localStorage.setItem(STORAGE_KEY, mode);
    applyTheme(mode);
}

export function toggleTheme(): ThemeMode {
    const next: ThemeMode = document.documentElement.classList.contains('dark') ? 'light' : 'dark';
    setTheme(next);
    return next;
}
