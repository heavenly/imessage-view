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
  conversations(filter?: string) {
    return requestJson<ConversationsResponse>(withQuery("/api/conversations", { filter }));
  },
  conversation(id: string | number, focus?: string | number | null) {
    return requestJson<ConversationShell>(withQuery(`/api/conversations/${id}`, { focus }));
  },
  messages(
    id: string | number,
    query: {
      page?: number;
      before?: number | null;
      after?: number | null;
      focus?: string | number | null;
    } = {},
  ) {
    return requestJson<MessagesResponse>(withQuery(`/api/conversations/${id}/messages`, query));
  },
  search(q: string, page = 0, signal?: AbortSignal) {
    return requestJson<SearchResponse>(withQuery("/api/search", { q, page }), signal);
  },
  attachments(query: { filter?: string; sync?: string; page?: number } = {}) {
    return requestJson<AttachmentsResponse>(withQuery("/api/attachments", query));
  },
  suggestions(filter: string, q: string, signal: AbortSignal) {
    return requestJson<string[]>(withQuery("/api/search/suggestions", { filter, q }), signal);
  },
  conversationAttachments(id: number, page: number) {
    return requestJson<ConversationAttachments>(withQuery(`/api/conversations/${id}/attachments`, { page }));
  },
  insights(id: string) {
    return requestJson<ConversationInsights>(`/api/conversations/${id}/insights`);
  },
  contact(id: string) {
    return requestJson<ContactInsights>(`/api/contacts/${id}/insights`);
  },
  recovery(page: number) {
    return requestJson<RecoveryResponse>(withQuery("/api/recovery", { page }));
  },
  findMy() {
    return requestJson<FindMyResponse>("/api/findmy");
  },
};
