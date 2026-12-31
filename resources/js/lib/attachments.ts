export const MAX_ATTACHMENTS_PER_MESSAGE = 10;
export const MAX_ATTACHMENT_BYTES = 20 * 1024 * 1024;

const PLAIN_TEXT_EXTENSIONS = new Set([
    'txt',
    'md',
    'markdown',
    'csv',
    'json',
    'rs',
    'ts',
    'tsx',
    'js',
    'jsx',
    'py',
    'go',
    'java',
    'c',
    'cc',
    'cpp',
    'h',
    'hpp',
    'cs',
    'php',
    'rb',
    'swift',
    'kt',
    'sql',
    'sh',
    'bash',
    'zsh',
    'ps1',
    'yaml',
    'yml',
    'toml',
    'xml',
    'html',
    'css',
    'scss',
    'svelte',
    'vue',
]);

const IMAGE_EXTENSIONS = new Set(['png', 'jpg', 'jpeg', 'webp', 'gif']);

export type ClientAttachmentIssue = 'size' | 'type';

export function fileExtension(name: string): string {
    const segment = name.split('.').pop();
    return segment ? segment.toLowerCase() : '';
}

export function isImageAttachmentName(name: string): boolean {
    return IMAGE_EXTENSIONS.has(fileExtension(name));
}

/** Short label for non-image chips in the composer (PDF, TXT, MD…). */
export function attachmentChipLabel(name: string): string {
    const extension = fileExtension(name);
    if (extension === 'pdf') {
        return 'PDF';
    }
    if (extension === 'markdown') {
        return 'MD';
    }
    if (extension.length > 0 && extension.length <= 4) {
        return extension.toUpperCase();
    }
    if (extension.length > 4) {
        return extension.slice(0, 4).toUpperCase();
    }
    return 'FILE';
}

export function isAllowedAttachmentName(name: string): boolean {
    const extension = fileExtension(name);
    return extension === 'pdf' || IMAGE_EXTENSIONS.has(extension) || PLAIN_TEXT_EXTENSIONS.has(extension);
}

export function clientAttachmentIssue(file: File): ClientAttachmentIssue | null {
    if (file.size > MAX_ATTACHMENT_BYTES) {
        return 'size';
    }
    if (!isAllowedAttachmentName(file.name)) {
        return 'type';
    }
    return null;
}

export function issueLabel(issue: ClientAttachmentIssue): string {
    if (issue === 'size') {
        return 'Supera 20 MiB y no se enviará.';
    }
    return 'Tipo no admitido; no se enviará.';
}

export function omittedReasonLabel(reason: string): string {
    switch (reason) {
        case 'size':
            return 'demasiado grande';
        case 'type':
            return 'tipo no admitido';
        case 'pdf_no_text':
            return 'PDF sin texto extraíble';
        case 'no_vision':
            return 'el modelo no admite imágenes (el archivo sigue en el historial; vuelve a listar modelos en Ajustes del provider si usas Ollama con visión)';
        default:
            return reason;
    }
}

export function formatByteSize(bytes: number): string {
    if (bytes < 1024) {
        return `${bytes} B`;
    }
    if (bytes < 1024 * 1024) {
        return `${(bytes / 1024).toFixed(1)} KiB`;
    }
    return `${(bytes / (1024 * 1024)).toFixed(1)} MiB`;
}
