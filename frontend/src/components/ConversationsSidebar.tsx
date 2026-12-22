import { ArchiveRestore, Ellipsis, MapPin, Monitor, Moon, Paperclip, Sun } from "lucide-react";
import { memo, useEffect, useRef, useState } from "react";
import { Link, useLocation, useMatch, useSearchParams } from "react-router-dom";

import { api } from "../api/client";
import type { ConversationsResponse } from "../api/types";
import { useAsync } from "../hooks/useAsync";
import { useTheme } from "../theme/ThemeProvider";
import { Avatar } from "./Avatar";
import { LoadMore } from "./LoadMore";
import { SearchField, useSearchQuery } from "./SearchField";
import { SearchResults } from "./SearchResults";
import { EmptyState, ErrorState, LoadingState } from "./StateViews";

function SidebarActions() {
  const location = useLocation();
  const { mode, cycleMode } = useTheme();
  const ThemeIcon = mode === "system" ? Monitor : mode === "dark" ? Moon : Sun;
  const menu = useRef<HTMLDetailsElement>(null);

  useEffect(() => {
    const details = menu.current!;
    function dismiss(event: Event) {
      if (!details.contains(event.target as Node)) details.open = false;
    }
    document.addEventListener("pointerdown", dismiss);
    document.addEventListener("focusin", dismiss);
    return () => {
      document.removeEventListener("pointerdown", dismiss);
      document.removeEventListener("focusin", dismiss);
    };
  }, []);

  return (
    <div className="sidebar-actions">
      <Link to="/findmy" title="Find My" aria-label="Find My" state={{ from: location.pathname + location.search }}>
        <MapPin size={19} />
      </Link>
      <button type="button" onClick={cycleMode} title={`Theme: ${mode}`} aria-label={`Theme: ${mode}`}>
        <ThemeIcon size={19} />
      </button>
      <details ref={menu} onKeyDown={(event) => {
        if (event.key === "Escape") {
          event.currentTarget.open = false;
          event.currentTarget.querySelector("summary")?.focus();
        }
      }}>
        <summary title="More options" aria-label="More options"><Ellipsis size={21} /></summary>
        <div className="sidebar-menu" onClick={() => { menu.current!.open = false; }}>
          <Link to="/attachments" state={{ background: location }}><Paperclip size={16} /> All attachments</Link>
          <Link to="/recovery" state={{ background: location }}><ArchiveRestore size={16} /> Attachment recovery</Link>
        </div>
      </details>
    </div>
  );
}

const ConversationList = memo(function ConversationList() {
  const conversationId = useMatch("/conversations/:id")?.params.id;
  const { data, error } = useAsync((signal) => api.conversations(undefined, signal), []);
  const [more, setMore] = useState<ConversationsResponse[]>([]);
  if (error) return <ErrorState error={error} label="Could not load conversations" />;
  if (!data) return <LoadingState />;
  if (!data.conversations.length) return <EmptyState label="No conversations yet" />;

  const last = more[more.length - 1] ?? data;
  const before = last.conversations[last.conversations.length - 1]?.id;
  return (
    <>
      {[data, ...more].flatMap((page) => page.conversations).map((chat) => (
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
      {last.hasMore && <LoadMore key={before} label="More conversations" load={async (signal) => {
        const page = await api.conversations(before, signal);
        setMore((pages) => [...pages, page]);
      }} />}
    </>
  );
});

export function ConversationsSidebar() {
  const [params, setParams] = useSearchParams();
  const home = useMatch("/");
  const [filter, setFilter] = useState(() => home ? params.get("q") ?? params.get("filter") ?? "" : "");
  const query = useSearchQuery(filter);

  return (
    <aside className="conversation-sidebar">
      <header className="sidebar-header">
        <div className="sidebar-title">
          <h1><Link to="/">Messages</Link></h1>
          <SidebarActions />
        </div>
        <SearchField value={filter} onChange={(value) => {
          setFilter(value);
          if (home && (params.has("q") || params.has("filter"))) {
            setParams(value ? { q: value } : {}, { replace: true });
          }
        }} />
      </header>
      <div className="conversation-list">
        {query ? <SearchResults query={query} key={query} /> : <ConversationList />}
      </div>
    </aside>
  );
}
