import { useState } from "react";
import { Link, useMatch, useSearchParams } from "react-router-dom";

import { api } from "../api/client";
import { useAsync } from "../hooks/useAsync";
import { Avatar } from "./Avatar";
import { SearchField, useSearchQuery } from "./SearchField";
import { SearchResults } from "./SearchResults";
import { EmptyState, ErrorState, LoadingState } from "./StateViews";

export function ConversationsSidebar() {
  const conversationId = useMatch("/conversations/:id")?.params.id;
  const [params] = useSearchParams();
  const home = useMatch("/");
  const [filter, setFilter] = useState(() => home ? params.get("filter") ?? "" : "");
  const query = useSearchQuery(filter);
  const { data, error, isLoading } = useAsync(() => api.conversations(), []);

  return (
    <aside className="conversation-sidebar">
      <header className="sidebar-header">
        <h1>Messages</h1>
        <SearchField id="sidebar-search" value={filter} onChange={setFilter} />
      </header>
      <div className="conversation-list">
        {query ? <SearchResults query={query} key={query} /> : (
          <>
            {isLoading && <LoadingState />}
            {error && <ErrorState error={error} label="Could not load conversations" />}
            {data?.conversations.length === 0 && <EmptyState label="No conversations yet" />}
            {data?.conversations.map((chat) => (
              <Link
                key={chat.id}
                to={`/conversations/${chat.id}`}
                className={`conversation-row ${String(chat.id) === conversationId ? "active" : ""}`}
              >
                <Avatar initial={chat.initial} label={chat.name} imageUrl={chat.hasPhoto ? `/conversations/${chat.id}/photo` : null} />
                <span>
                  <strong>{chat.name}</strong>
                  <small>{chat.lastPreview}</small>
                </span>
                <time>{chat.relativeDate}</time>
              </Link>
            ))}
          </>
        )}
      </div>
    </aside>
  );
}
