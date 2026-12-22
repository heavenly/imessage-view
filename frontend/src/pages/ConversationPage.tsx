import { Download, Info, MessagesSquare } from "lucide-react";
import { useState } from "react";
import { Navigate, useLocation, useParams, useSearchParams } from "react-router-dom";

import { api } from "../api/client";
import type { Attachment, ListedAttachment } from "../api/types";
import { AttachmentCard } from "../components/AttachmentCard";
import { Avatar } from "../components/Avatar";
import { ConversationDetails } from "../components/ConversationDetails";
import { ExportDialog } from "../components/ExportDialog";
import { LoadMore } from "../components/LoadMore";
import { MediaPreviewModal } from "../components/MediaPreviewModal";
import { MessagesView } from "../components/MessagesView";
import { EmptyState, ErrorState, LoadingState } from "../components/StateViews";
import { Tabs } from "../components/Tabs";
import { useAsync } from "../hooks/useAsync";

export function ConversationPage() {
  const { conversationId } = useParams();
  const { key } = useLocation();
  const [params] = useSearchParams();
  const focus = params.get("focus");

  if (!conversationId) {
    return (
      <main className="main-panel welcome">
        <MessagesSquare size={44} strokeWidth={1.5} />
        <h2>Select a conversation</h2>
        <span>Browse your messages or search the archive.</span>
      </main>
    );
  }

  return <ConversationPanel key={key} id={conversationId} focus={focus} />;
}

function ConversationPanel({ id, focus }: { id: string; focus: string | null }) {
  const [tab, setTab] = useState("messages");
  const [dialog, setDialog] = useState<"details" | "export" | null>(null);
  const [preview, setPreview] = useState<Attachment | null>(null);
  const { data: chat, error } = useAsync(() => api.conversation(id, focus), [id, focus]);
  const messages = useAsync(() => api.messages(id, { focus }), [id, focus]);
  const insights = useAsync(() => api.insights(id), [id]);

  if (error) return <ErrorState error={error} label="Could not load conversation" />;
  if (!chat) return <LoadingState />;
  if (String(chat.conversationId) !== id) {
    return <Navigate replace to={`/conversations/${chat.conversationId}${focus ? "?focus=" + focus : ""}`} />;
  }

  const stats = insights.data;
  const status = chat.isGroup ? chat.participantSummary :
    stats?.avgTheirResponse ? "Responds in ~" + stats.avgTheirResponse : "";
  return (
    <main className="main-panel">
      <header className="conversation-header">
        <button className="chat-title" onClick={() => setDialog("details")}>
          <Avatar
            initial={chat.contactInitial}
            imageUrl={chat.hasPhoto ? `/conversations/${id}/photo` : null}
            label={chat.contactName}
          />
          <span>
            <strong>{chat.contactName}</strong>
            {status && <small>{status}</small>}
          </span>
        </button>
        <div className="header-actions">
          <button className="icon-button" onClick={() => setDialog("details")} title="Conversation info"><Info size={19} /></button>
          <button className="icon-button" onClick={() => setDialog("export")} title="Export messages"><Download size={19} /></button>
        </div>
      </header>
      <Tabs
        active={tab}
        onChange={setTab}
        tabs={[
          { id: "messages", label: "Messages" },
          { id: "attachments", label: "Attachments · " + chat.attachmentCount },
        ]}
      />
      {tab === "messages" ? (
        messages.error ? <ErrorState error={messages.error} label="Could not load messages" /> :
          messages.data ? <MessagesView initial={messages.data} onPreview={setPreview} /> : <LoadingState />
      ) : (
        <ConversationFiles id={id} onPreview={setPreview} />
      )}
      {dialog === "details" && <ConversationDetails chat={chat} insights={insights} onClose={() => setDialog(null)} />}
      {dialog === "export" && <ExportDialog chat={chat} onClose={() => setDialog(null)} />}
      {preview && <MediaPreviewModal attachment={preview} onClose={() => setPreview(null)} />}
    </main>
  );
}

function ConversationFiles({ id, onPreview }: { id: string; onPreview: (file: Attachment) => void }) {
  const { data, error } = useAsync(() => api.conversationAttachments(id, 0), [id]);
  const [more, setMore] = useState<ListedAttachment[]>([]);
  const [page, setPage] = useState(1);
  const [done, setDone] = useState(false);

  if (error) return <ErrorState error={error} />;
  if (!data) return <LoadingState />;
  if (!data.attachments.length) return <EmptyState label="No attachments found" />;

  return (
    <section className="files-view">
      <div className="attachment-grid">
        {[...data.attachments, ...more].map((file) => (
          <AttachmentCard key={file.id} attachment={file} onPreview={onPreview} />
        ))}
      </div>
      {data.hasMore && !done && (
        <LoadMore key={page} label="More attachments" load={async () => {
          const next = await api.conversationAttachments(id, page);
          setMore((current) => [...current, ...next.attachments]);
          setPage(next.page + 1);
          setDone(!next.hasMore);
        }} />
      )}
    </section>
  );
}
