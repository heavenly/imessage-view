import { useState } from "react";
import { useLocation, useSearchParams } from "react-router-dom";

import { api } from "../api/client";
import type { Attachment } from "../api/types";
import { AttachmentCard } from "../components/AttachmentCard";
import { MediaPreviewModal } from "../components/MediaPreviewModal";
import { Pagination } from "../components/Pagination";
import { EmptyState, ErrorState, LoadingState } from "../components/StateViews";
import { useAsync } from "../hooks/useAsync";

export function Attachments() {
  const location = useLocation();
  const [params, setParams] = useSearchParams();
  const [preview, setPreview] = useState<Attachment | null>(null);
  const filter = params.get("filter") ?? "";
  const sync = params.get("sync") ?? "";
  const page = Number(params.get("page") ?? "1");
  const { data, isLoading, error } = useAsync((signal) => api.attachments({ filter, sync, page }, signal), [filter, sync, page]);

  function update(key: string, value: string) {
    if (value) params.set(key, value);
    else params.delete(key);
    params.delete("page");
    setParams(params, { replace: true, state: location.state });
  }

  return (
    <>
      <div className="attachment-filters">
        <select aria-label="Attachment type" value={filter} onChange={(event) => update("filter", event.target.value)}>
          <option value="">All types {data?.totalCount}</option>
          <option value="image">Images {data?.imageCount}</option>
          <option value="video">Videos {data?.videoCount}</option>
          <option value="audio">Audio {data?.audioCount}</option>
          <option value="other">Other {data?.otherCount}</option>
        </select>
        <select aria-label="Availability" value={sync} onChange={(event) => update("sync", event.target.value)}>
          <option value="">Any status</option>
          <option value="local">Local</option>
          <option value="icloud">iCloud</option>
          <option value="missing">Missing</option>
        </select>
      </div>
      {isLoading && <LoadingState />}
      {error && <ErrorState error={error} label="Could not load attachments" />}
      {data && (
        <>
          {!data.attachments.length && <EmptyState label="No attachments found" />}
          <section className="attachment-grid">
            {data.attachments.map((file) => (
              <AttachmentCard key={file.id} attachment={file} onPreview={setPreview} showConversation />
            ))}
          </section>
          <Pagination page={data.page} totalPages={data.totalPages} />
        </>
      )}
      {preview && <MediaPreviewModal attachment={preview} onClose={() => setPreview(null)} />}
    </>
  );
}
