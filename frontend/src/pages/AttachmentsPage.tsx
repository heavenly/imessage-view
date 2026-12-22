import { useState } from "react";
import { useSearchParams } from "react-router-dom";

import { api } from "../api/client";
import type { Attachment } from "../api/types";
import { AttachmentCard } from "../components/AttachmentCard";
import { Pagination } from "../components/Pagination";
import { EmptyState, ErrorState, LoadingState } from "../components/StateViews";
import { MediaPreviewModal } from "../components/MediaPreviewModal";
import { useAsync } from "../hooks/useAsync";

const filters = ["", "image", "video", "audio", "other"];
const syncFilters = ["", "local", "icloud", "missing"];

export function AttachmentsPage() {
  const [params, setParams] = useSearchParams();
  const [preview, setPreview] = useState<Attachment | null>(null);
  const filter = params.get("filter") ?? "";
  const sync = params.get("sync") ?? "";
  const page = Number(params.get("page") ?? "1");
  const state = useAsync(() => api.attachments({ filter, sync, page }), [filter, sync, page]);

  function setFilter(nextFilter: string) {
    setParams({ ...(nextFilter ? { filter: nextFilter } : {}), ...(sync ? { sync } : {}), page: "1" });
  }

  function setSync(nextSync: string) {
    setParams({ ...(filter ? { filter } : {}), ...(nextSync ? { sync: nextSync } : {}), page: "1" });
  }

  return (
    <main className="main-panel page-panel" key={params.toString()}>
      <header className="page-header">
        <h2>Attachments</h2>
      </header>
      {state.isLoading ? <LoadingState /> : null}
      {state.error ? <ErrorState error={state.error} label="Could not load attachments" /> : null}
      {state.data ? (
        <>
          <div className="stats-row">
            {filters.map((item) => (
              <button key={item || "all"} className={filter === item ? "active" : ""} type="button" onClick={() => setFilter(item)}>
                <strong>{countForFilter(state.data!, item)}</strong>
                <span>{item || "All"}</span>
              </button>
            ))}
          </div>
          <div className="tabs">
            {syncFilters.map((item) => (
              <button key={item || "all-sync"} className={sync === item ? "active" : ""} type="button" onClick={() => setSync(item)}>
                {item === "icloud" ? "iCloud" : item || "All"}
              </button>
            ))}
          </div>
          {!state.data.attachments.length && <EmptyState label="No attachments found" />}
          <section className="attachment-grid">
            {state.data.attachments.map((attachment) => (
              <AttachmentCard key={attachment.id} attachment={attachment} onPreview={setPreview} />
            ))}
          </section>
          <Pagination page={state.data.page} totalPages={state.data.totalPages} />
        </>
      ) : null}
      {preview ? <MediaPreviewModal attachment={preview} onClose={() => setPreview(null)} /> : null}
    </main>
  );
}

function countForFilter(data: { totalCount: number; imageCount: number; videoCount: number; audioCount: number; otherCount: number }, filter: string) {
  if (filter === "image") return data.imageCount;
  if (filter === "video") return data.videoCount;
  if (filter === "audio") return data.audioCount;
  if (filter === "other") return data.otherCount;
  return data.totalCount;
}
