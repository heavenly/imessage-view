import { ArrowDown, ChevronLeft, ChevronRight, Grid2X2 } from "lucide-react";
import { useLayoutEffect, useRef, useState } from "react";
import { Link, useNavigate } from "react-router-dom";

import { api } from "../api/client";
import type { Attachment, Message, MessageGroup, MessagesResponse } from "../api/types";
import { AttachmentCard, Thumbnail } from "./AttachmentCard";
import { Avatar } from "./Avatar";
import { LoadMore } from "./LoadMore";
import { EmptyState } from "./StateViews";
import { Tapbacks } from "./Tapbacks";

type Preview = (attachment: Attachment) => void;

function bubbleClass(message: Message, next?: Message) {
  const breakAfter = message.mediaAttachments.length || next?.isMediaOnly || next?.reactions.length;
  return breakAfter ? "bubble break-after" : "bubble";
}

function Photos({ photos, onPreview }: { photos: Attachment[]; onPreview: Preview }) {
  const [index, setIndex] = useState(0);
  const [grid, setGrid] = useState(false);
  const active = photos[index];

  return (
    <div className="photos">
      {photos.length > 1 && (
        <div className="photo-controls">
          <button title="Previous image" onClick={() => { setGrid(false); setIndex((index + photos.length - 1) % photos.length); }}>
            <ChevronLeft size={16} />
          </button>
          <button title="Toggle photo grid" onClick={() => setGrid(!grid)}>
            <Grid2X2 size={14} /> {index + 1} / {photos.length}
          </button>
          <button title="Next image" onClick={() => { setGrid(false); setIndex((index + 1) % photos.length); }}>
            <ChevronRight size={16} />
          </button>
        </div>
      )}
      {grid ? (
        <div className="photo-grid">
          {photos.map((file, i) => (
            <Thumbnail key={file.id} attachment={file} onPreview={() => { setIndex(i); onPreview(file); }} />
          ))}
        </div>
      ) : active.fileExists ? (
        <Thumbnail key={active.id} attachment={active} onPreview={onPreview} inlinePhoto />
      ) : <span className="muted">Photo unavailable</span>}
    </div>
  );
}

// A page boundary can split one sender's run across two API groups.
function sameSender(group: MessageGroup, other?: MessageGroup) {
  if (!other || group.isFromMe !== other.isFromMe) return false;
  return group.isFromMe || (
    group.senderId === other.senderId && group.messages[0].senderName === other.messages[0].senderName
  );
}

export function MessagesView({ initial, onPreview }: { initial: MessagesResponse; onPreview: Preview }) {
  const [data, setData] = useState(initial);
  const [away, setAway] = useState(false);
  const scroller = useRef<HTMLElement>(null);
  const atBottom = useRef(initial.focusId == null);
  const anchor = useRef<{ row: Element; top: number } | null>(null);
  const navigate = useNavigate();
  const { conversationId, focusId, hasMore, hasNewer, firstMessageId, lastMessageId } = data;

  useLayoutEffect(() => {
    const view = scroller.current;
    if (!view) return;
    const focus = view.querySelector(".focused");
    if (focus) focus.scrollIntoView({ block: "center" });
    else view.scrollTop = view.scrollHeight;
  }, []);

  useLayoutEffect(() => {
    const view = scroller.current;
    if (view && anchor.current) {
      const { row, top } = anchor.current;
      view.scrollTop += row.getBoundingClientRect().top - top;
      anchor.current = null;
    }
  }, [firstMessageId]);

  async function load(older: boolean) {
    const page = await api.messages(conversationId, older ? { before: firstMessageId } : { after: lastMessageId });
    if (older) {
      const row = scroller.current?.querySelector("[data-message-id]");
      if (row) anchor.current = { row, top: row.getBoundingClientRect().top };
    }
    setData((current) => older ? {
      ...current,
      groups: [...page.groups, ...current.groups],
      firstMessageId: page.firstMessageId ?? current.firstMessageId,
      hasMore: page.hasMore,
    } : {
      ...current,
      groups: [...current.groups, ...page.groups],
      lastMessageId: page.lastMessageId ?? current.lastMessageId,
      hasNewer: page.hasNewer,
    });
  }

  if (!data.groups.length) return <EmptyState label="No messages in this conversation" />;
  let lastDate: string | null = null;
  return (
    <div className="thread">
      <section
        className="messages-view"
        ref={scroller}
        onScroll={({ currentTarget: view }) => {
          const remaining = view.scrollHeight - view.scrollTop - view.clientHeight;
          atBottom.current = remaining < 1;
          setAway(remaining > 250);
        }}
        onLoadCapture={({ currentTarget: view, target }) => {
          if (atBottom.current && target instanceof HTMLImageElement && target.closest(".photos")) {
            view.scrollTop = view.scrollHeight;
          }
        }}
      >
        {hasMore && <LoadMore key={"before-" + firstMessageId} label="Load older messages" load={() => load(true)} />}
        {data.groups.map((group, index) => {
          const first = group.messages[0];
          const showSender = !group.isFromMe && data.isGroup;
          const photo = first.hasSenderPhoto ? `/contacts/${first.senderId}/photo` : null;
          const date = group.dateSeparator !== lastDate ? group.dateSeparator : null;
          if (date) lastDate = date;
          const next = data.groups[index + 1];
          const startsRun = date !== null || !sameSender(group, data.groups[index - 1]);
          const endsRun = !sameSender(group, next) || (next.dateSeparator !== null && next.dateSeparator !== lastDate);
          const nextInRun = endsRun ? undefined : next.messages[0];
          const name = first.senderName || "Unknown";
          return (
            <div
              key={first.id}
              className={`message-group${showSender ? " with-sender" : ""}${endsRun ? " run-end" : ""}`}
            >
              {date && <div className="date-separator">{date}</div>}
              {showSender && startsRun && (
                <div className="sender">
                  {first.senderId ? <Link to={`/contacts/${first.senderId}`}>{name}</Link> : name}
                </div>
              )}
              {showSender && endsRun && (
                <Avatar initial={first.senderInitial ?? "?"} label={name} imageUrl={photo} />
              )}
              {group.messages.map((message, i) => (
                <article
                  key={message.id}
                  data-message-id={message.id}
                  className={`message-row ${message.isFromMe ? "from-me" : "from-them"} ${message.id === focusId ? "focused" : ""}`}
                >
                  <div className="message-stack">
                    {message.reactions.length > 0 && <Tapbacks reactions={message.reactions} />}
                    {message.bodyHtml && (
                      <div
                        className={bubbleClass(message, group.messages[i + 1] ?? nextInRun)}
                        dangerouslySetInnerHTML={{ __html: message.bodyHtml }}
                      />
                    )}
                    {message.mediaAttachments.length > 0 && <Photos photos={message.mediaAttachments} onPreview={onPreview} />}
                    {message.fileAttachments.map((file) => file.isSticker && file.fileExists && file.isImage ?
                      <Thumbnail key={file.id} attachment={file} onPreview={onPreview} /> :
                      <AttachmentCard key={file.id} attachment={file} onPreview={onPreview} />
                    )}
                  </div>
                  <time>{message.timeFormatted}</time>
                </article>
              ))}
            </div>
          );
        })}
        {hasNewer && <LoadMore key={"after-" + lastMessageId} label="Load newer messages" load={() => load(false)} />}
      </section>
      {(away || hasNewer) && (
        <button
          className="icon-button jump-latest"
          title="Scroll to bottom"
          onClick={() => hasNewer ? navigate("/conversations/" + conversationId) : scroller.current?.scrollTo({ top: scroller.current.scrollHeight })}
        >
          <ArrowDown size={18} />
        </button>
      )}
    </div>
  );
}
