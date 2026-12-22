import { useSearchParams } from "react-router-dom";

import { SearchField, useSearchQuery } from "../components/SearchField";
import { SearchResults } from "../components/SearchResults";
import { EmptyState } from "../components/StateViews";

export function SearchPage() {
  const [params, setParams] = useSearchParams();
  const value = params.get("q") ?? "";
  const query = useSearchQuery(value);

  return (
    <main className="main-panel page-panel">
      <header className="page-header">
        <h2>Search messages</h2>
        <SearchField
          id="message-search"
          autoFocus
          value={value}
          onChange={(q) => setParams(q ? { q } : {}, { replace: true })}
        />
      </header>
      {query ? <SearchResults query={query} key={query} /> :
        <EmptyState label="Search by text, sender, conversation, date, or attachment type." />}
    </main>
  );
}
