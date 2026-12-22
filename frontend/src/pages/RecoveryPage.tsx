import { Link, useSearchParams } from "react-router-dom";

import { api } from "../api/client";
import { Pagination } from "../components/Pagination";
import { EmptyState, ErrorState, LoadingState } from "../components/StateViews";
import { useAsync } from "../hooks/useAsync";

export function RecoveryPage() {
  const [params] = useSearchParams();
  const page = Number(params.get("page") ?? "1");
  const { data, isLoading, error } = useAsync(() => api.recovery(page), [page]);

  return (
    <main className="main-panel page-panel" key={page}>
      <header className="page-header">
        <h2>Attachment recovery</h2>
        <span className="muted">To scan a local backup, run <code>cargo run -- scan-ios-backup --backup-path &lt;dir&gt;</code>.</span>
      </header>
      {isLoading && <LoadingState />}
      {error && <ErrorState error={error} />}
      {data && (
        <>
          <div className="stats-row recovery-stats">
            <div><strong>{data.totalMissing}</strong> Missing</div>
            <div><strong>{data.icloudCount}</strong> In iCloud</div>
            <div><strong>{data.backupCount}</strong> In backup</div>
          </div>
          {!data.attachments.length && <EmptyState label="No missing attachments" />}
          <section className="attachment-grid">
            {data.attachments.map((file) => (
              <article key={file.id} className="attachment-meta recovery-file">
                <strong title={file.displayName}>{file.displayName}</strong>
                <span>{file.size} · {file.date}</span>
                {file.conversationId &&
                  <Link to={`/conversations/${file.conversationId}`}>{file.conversationName || "Conversation"}</Link>}
                <span>{file.syncStatus === "icloud" ? "Available in iCloud" : file.syncStatus === "local" ? "Missing locally" : file.syncStatus}
                  {file.hasBackup && " · Found in backup"}
                </span>
              </article>
            ))}
          </section>
          <Pagination page={data.page} totalPages={data.totalPages} />
        </>
      )}
    </main>
  );
}
