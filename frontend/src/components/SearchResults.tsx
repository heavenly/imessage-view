import { useState } from "react";
import { Link } from "react-router-dom";

import { api } from "../api/client";
import type { SearchResponse } from "../api/types";
import { useAsync } from "../hooks/useAsync";
import { Avatar } from "./Avatar";
import { LoadMore } from "./LoadMore";
import { EmptyState, ErrorState, LoadingState } from "./StateViews";

export function SearchResults({ query }: { query: string }) {
  const { data, error, isLoading } = useAsync((signal) => api.search(query, 0, signal), [query]);
  const [pages, setPages] = useState<SearchResponse[]>([]);

  if (isLoading) return <LoadingState label="Searching…" />;
  if (error) return <ErrorState label="Search failed" error={error} />;
  if (!data || (!data.conversationResults.length && !data.messageResults.length)) {
    return <EmptyState label="No matching conversations or messages" />;
  }
  const last = pages[pages.length - 1] ?? data;
  return (
    <section className="search-results">
      {data.conversationResults.length > 0 && <h3>Conversations</h3>}
      {data.conversationResults.map((chat) => (
        <Link key={chat.id} to={`/conversations/${chat.id}`} className="person">
          <Avatar initial={chat.initial} label={chat.name} imageUrl={chat.hasPhoto ? `/conversations/${chat.id}/photo` : null} />
          <strong>{chat.name}</strong>
        </Link>
      ))}
      <h3>Messages{data.totalMessageCount != null && " · " + data.totalMessageCount.toLocaleString()}</h3>
      {[data, ...pages].flatMap((page) => page.messageResults).map((message) => (
        <Link key={message.id} to={`/conversations/${message.conversationId}?focus=${message.id}`} className="result-row">
          <strong>{message.conversationLabel}</strong>
          <small>{message.senderLabel} · {message.dateFormatted}</small>
          <span dangerouslySetInnerHTML={{ __html: message.snippet }} />
        </Link>
      ))}
      {last.hasMore && (
        <LoadMore key={last.nextPage} label="More results" load={async (signal) => {
          const next = await api.search(query, last.nextPage, signal);
          setPages((current) => [...current, next]);
        }} />
      )}
    </section>
  );
}
