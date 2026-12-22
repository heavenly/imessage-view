import type {
  AttachmentsResponse,
  ContactInsights,
  ConversationAttachments,
  ConversationInsights,
  FindMyResponse,
  RecoveryResponse,
  ConversationShell,
  ConversationsResponse,
  MessagesResponse,
  SearchResponse,
} from "./types";

type QueryValue = string | number | boolean | null | undefined;

function withQuery(path: string, query: Record<string, QueryValue> = {}) {
  const params = new URLSearchParams();

  Object.entries(query).forEach(([key, value]) => {
    if (value !== undefined && value !== null && value !== "") {
      params.set(key, String(value));
    }
  });

  const qs = params.toString();
  return qs ? `${path}?${qs}` : path;
}

async function requestJson<T>(path: string, signal?: AbortSignal): Promise<T> {
  const response = await fetch(path, {
    headers: { Accept: "application/json" },
    signal,
  });

  if (!response.ok) {
    throw new Error(`Request failed: ${response.status} ${response.statusText}`);
  }

  return response.json() as Promise<T>;
}

export const api = {
  conversations(before?: number, signal?: AbortSignal) {
    return requestJson<ConversationsResponse>(withQuery("/api/conversations", { before, limit: 60 }), signal);
  },
  conversation(id: string | number, focus?: string | number | null, signal?: AbortSignal) {
    return requestJson<ConversationShell>(withQuery(`/api/conversations/${id}`, { focus, include_attachment_count: false }), signal);
  },
  messages(
    id: string | number,
    query: {
      page?: number;
      before?: number | null;
      after?: number | null;
      focus?: string | number | null;
    } = {},
    signal?: AbortSignal,
  ) {
    return requestJson<MessagesResponse>(withQuery(`/api/conversations/${id}/messages`, query), signal);
  },
  search(q: string, page = 0, signal?: AbortSignal) {
    return requestJson<SearchResponse>(withQuery("/api/search", { q, page, include_total: page === 0 }), signal);
  },
  attachments(query: { filter?: string; sync?: string; page?: number } = {}, signal?: AbortSignal) {
    return requestJson<AttachmentsResponse>(withQuery("/api/attachments", query), signal);
  },
  suggestions(filter: string, q: string, signal: AbortSignal) {
    return requestJson<string[]>(withQuery("/api/search/suggestions", { filter, q }), signal);
  },
  conversationAttachments(id: number, page: number, signal?: AbortSignal) {
    return requestJson<ConversationAttachments>(withQuery(`/api/conversations/${id}/attachments`, { page }), signal);
  },
  insights(id: string, signal?: AbortSignal) {
    return requestJson<ConversationInsights>(`/api/conversations/${id}/insights`, signal);
  },
  contact(id: string, signal?: AbortSignal) {
    return requestJson<ContactInsights>(`/api/contacts/${id}/insights`, signal);
  },
  recovery(page: number, signal?: AbortSignal) {
    return requestJson<RecoveryResponse>(withQuery("/api/recovery", { page }), signal);
  },
  findMy(signal?: AbortSignal) {
    return requestJson<FindMyResponse>("/api/findmy", signal);
  },
};
