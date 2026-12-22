import { Download, File, Image, Music, Play } from "lucide-react";
import { useState } from "react";
import { Link } from "react-router-dom";

import type { Attachment, ListedAttachment } from "../api/types";

interface Props {
  attachment: Attachment | ListedAttachment;
  onPreview: (attachment: Attachment) => void;
}

export function Thumbnail({ attachment, onPreview, inlinePhoto }: Props & { inlinePhoto?: boolean }) {
  const [failedUrl, setFailedUrl] = useState<string>();
  const Icon = attachment.isImage ? Image : attachment.isVideo ? Play : attachment.isAudio ? Music : File;
  const canPreview = attachment.fileExists && (attachment.isImage || attachment.isVideo);
  const canResize = inlinePhoto && !failedUrl && (
    /^image\/(jpe?g|heic|heif|png)$/i.test(attachment.mimeType ?? "") ||
    /\.(jpe?g|heic|heif|png)$/i.test(attachment.displayName)
  );
  const src = canResize
    ? `${attachment.thumbnailUrl}?inline=true`
    : inlinePhoto ? attachment.previewUrl : attachment.thumbnailUrl;
  return (
    <button
      type="button"
      className="attachment-preview"
      title={canPreview ? "Preview " + attachment.displayName : attachment.displayName}
      onClick={() => onPreview(attachment)}
      disabled={!canPreview}
    >
      {canPreview && src !== failedUrl ? (
        <img
          src={src}
          alt={attachment.displayName}
          loading="lazy"
          onError={() => setFailedUrl(src)}
        />
      ) : <Icon size={22} />}
    </button>
  );
}

export function AttachmentCard({ attachment, onPreview, showConversation }: Props & { showConversation?: boolean }) {
  const listed = "syncStatus" in attachment ? attachment : null;
  return (
    <article className={attachment.fileExists ? "attachment-card" : "attachment-card missing"}>
      <Thumbnail attachment={attachment} onPreview={onPreview} />
      <div className="attachment-meta">
        <strong title={attachment.displayName}>{attachment.displayName}</strong>
        <span>{attachment.size} · {attachment.mimeType || "file"}</span>
        {listed && <span>{listed.date} · {listed.syncStatus === "icloud" ? "iCloud" : listed.syncStatus}</span>}
        {showConversation && listed?.conversationId && (
          <Link to={`/conversations/${listed.conversationId}`}>{listed.conversationName || "Conversation"}</Link>
        )}
        {!attachment.fileExists && <em>File unavailable</em>}
      </div>
      {attachment.fileExists && (
        <a className="icon-button" href={attachment.downloadUrl} download title={"Download " + attachment.displayName}>
          <Download size={18} />
        </a>
      )}
    </article>
  );
}
