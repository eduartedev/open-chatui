export type AttachmentSummary = {
    id: number;
    original_name: string;
    kind: 'image' | 'text' | 'pdf';
    byte_size: number;
};

export type ChatMessage = {
    id: number;
    role: string;
    content: string;
    status: string;
    error?: string | null;
    meta?: {
        reasoning?: string;
    };
    attachments?: AttachmentSummary[];
};

export type AttachmentNotice = {
    name: string;
    reason: string;
};

export type ComposerSendPayload = {
    content: string;
    files: File[];
};
