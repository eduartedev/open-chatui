import DOMPurify from 'dompurify';
import { marked } from 'marked';

marked.setOptions({
    gfm: true,
    breaks: true,
});

const renderer = new marked.Renderer();

renderer.code = ({ text, lang }) => {
    const language = lang ? ` data-language="${lang}"` : '';
    const escaped = text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');

    return `<div class="code-block relative"><button type="button" class="copy-code absolute right-2 top-2 rounded bg-zinc-700 px-2 py-0.5 text-[10px] uppercase tracking-wide text-zinc-200" data-copy-code>Copiar</button><pre><code${language}>${escaped}</code></pre></div>`;
};

marked.use({ renderer });

const ALLOWED_TAGS = [
    'a',
    'blockquote',
    'br',
    'button',
    'code',
    'div',
    'del',
    'em',
    'h1',
    'h2',
    'h3',
    'h4',
    'li',
    'ol',
    'p',
    'pre',
    'strong',
    'table',
    'tbody',
    'td',
    'th',
    'thead',
    'tr',
    'ul',
];

const ALLOWED_ATTR = ['href', 'title', 'class', 'data-language', 'data-copy-code', 'type'];

export function renderSafeMarkdown(source: string): string {
    const trimmed = source.trim();
    if (!trimmed) {
        return '';
    }

    const raw = marked.parse(trimmed, { async: false }) as string;

    return DOMPurify.sanitize(raw, {
        ALLOWED_TAGS,
        ALLOWED_ATTR,
    });
}
