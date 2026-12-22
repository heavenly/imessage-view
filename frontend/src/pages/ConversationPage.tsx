import { ChevronLeft, Download, Info, MessagesSquare } from "lucide-react";
import { useState } from "react";
import { Link, Navigate, useLocation, useParams, useSearchParams } from "react-router-dom";

import { api } from "../api/client";
import type { Attachment } from "../api/types";
import { Avatar } from "../components/Avatar";
import { ConversationDetails } from "../components/ConversationDetails";
import { ExportDialog } from "../components/ExportDialog";
import { MediaPreviewModal } from "../components/MediaPreviewModal";
import { MessagesView } from "../components/MessagesView";
import { ErrorState, LoadingState } from "../components/StateViews";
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
  const [dialog, setDialog] = useState<"details" | "export" | null>(null);
  const [preview, setPreview] = useState<Attachment | null>(null);
  const { data: chat, error } = useAsync((signal) => api.conversation(id, focus, signal), [id, focus]);
  const messages = useAsync((signal) => api.messages(id, { focus }, signal), [id, focus]);
  const insights = useAsync((signal) => api.insights(id, signal), [id], dialog === "details");

  const back = (
    <Link className="mobile-back" to="/" aria-label="Back to messages" title="Back to messages">
      <ChevronLeft size={25} />
    </Link>
  );
  if (!chat) return (
    <main className="main-panel">
      {back}
      {error ? <ErrorState error={error} label="Could not load conversation" /> : <LoadingState />}
    </main>
  );
  if (String(chat.conversationId) !== id) {
    return <Navigate replace to={`/conversations/${chat.conversationId}${focus ? "?focus=" + focus : ""}`} />;
  }

  const stats = insights.data;
  const status = chat.isGroup ? chat.participantSummary :
    stats?.avgTheirResponse ? "Responds in ~" + stats.avgTheirResponse : "";
  return (
    <main className="main-panel">
      <header className="conversation-header">
        {back}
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
      {messages.error ? <ErrorState error={messages.error} label="Could not load messages" /> :
        messages.data ? <MessagesView initial={messages.data} onPreview={setPreview} /> : <LoadingState />}
      {dialog === "details" && <ConversationDetails chat={chat} insights={insights} onClose={() => setDialog(null)} />}
      {dialog === "export" && <ExportDialog chat={chat} onClose={() => setDialog(null)} />}
      {preview && <MediaPreviewModal attachment={preview} onClose={() => setPreview(null)} />}
    </main>
  );
}
