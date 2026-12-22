import { ArrowDown, ChevronLeft, ChevronRight, Grid2X2 } from "lucide-react";
import { memo, useLayoutEffect, useMemo, useRef, useState } from "react";
import { Link, useNavigate } from "react-router-dom";

import { api } from "../api/client";
import type { Attachment, Message, MessageGroup, MessagesResponse } from "../api/types";
import { AttachmentCard, Thumbnail } from "./AttachmentCard";
import { Avatar } from "./Avatar";
import { LoadMore } from "./LoadMore";
import { EmptyState } from "./StateViews";
import { Tapbacks } from "./Tapbacks";

type Preview = (attachment: Attachment) => void;

const PAGE_WINDOW = 6;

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

interface MessageGroupProps {
  group: MessageGroup;
  date: string | null;
  showSender: boolean;
  startsRun: boolean;
  endsRun: boolean;
  nextInRun?: Message;
  focusId: number | null;
  onPreview: Preview;
}

const MessageGroupView = memo(function MessageGroupView({
  group, date, showSender, startsRun, endsRun, nextInRun, focusId, onPreview,
}: MessageGroupProps) {
  const first = group.messages[0];
  const name = first.senderName || "Unknown";
  const photo = first.hasSenderPhoto ? `/contacts/${first.senderId}/photo` : null;
  return (
    <div className={`message-group${showSender ? " with-sender" : ""}${endsRun ? " run-end" : ""}`}>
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
});

function trimPages(view: HTMLElement, pages: MessagesResponse[]) {
  if (pages.length <= PAGE_WINDOW) return;

  // A slow request can finish after the user has scrolled to the opposite end.
  // Keep the replacement loader at least one viewport away from the visible rows.
  const first = view.querySelector(`[data-message-id="${pages[1].firstMessageId}"]`)!;
  const last = view.querySelector(`[data-message-id="${pages[pages.length - 2].lastMessageId}"]`)!;
  const bounds = view.getBoundingClientRect();
  const top = first.getBoundingClientRect().top;
  const above = bounds.top - top;
  const below = last.getBoundingClientRect().bottom - bounds.bottom;
  if (above > bounds.height && above > below) {
    return { pages: pages.slice(1), anchor: { row: first, top } };
  }
  if (below > bounds.height) return { pages: pages.slice(0, -1), anchor: null };
}

export function MessagesView({ initial, onPreview }: { initial: MessagesResponse; onPreview: Preview }) {
  const [pages, setPages] = useState([initial]);
  const [away, setAway] = useState(false);
  const scroller = useRef<HTMLElement>(null);
  const atBottom = useRef(initial.focusId == null);
  const anchor = useRef<{ row: Element; top: number } | null>(null);
  const photoFrame = useRef<number | null>(null);
  const navigate = useNavigate();
  const { conversationId, focusId, isGroup } = initial;
  const { firstMessageId, hasMore } = pages[0];
  const { lastMessageId, hasNewer } = pages[pages.length - 1];

  function updateScroll(view: HTMLElement) {
    const remaining = view.scrollHeight - view.scrollTop - view.clientHeight;
    atBottom.current = !hasNewer && remaining < 1;
    setAway(remaining > 250);
  }

  useLayoutEffect(() => {
    const view = scroller.current;
    if (!view) return;
    if (pages.length === 1 && pages[0] === initial) {
      const focus = view.querySelector(".focused");
      if (focus) focus.scrollIntoView({ block: "center" });
      else view.scrollTop = view.scrollHeight;
    } else if (anchor.current) {
      const { row, top } = anchor.current;
      view.scrollTop += row.getBoundingClientRect().top - top;
    }
    const trimmed = trimPages(view, pages);
    anchor.current = trimmed?.anchor ?? null;
    if (trimmed) setPages(trimmed.pages);
    else updateScroll(view);
  }, [pages]);

  useLayoutEffect(() => () => {
    if (photoFrame.current !== null) cancelAnimationFrame(photoFrame.current);
    photoFrame.current = null;
  }, []);

  async function load(older: boolean, signal: AbortSignal) {
    const query = older ? { before: firstMessageId } : { after: lastMessageId };
    const page = await api.messages(conversationId, query, signal);
    if (signal.aborted) return;
    if (!page.groups.length || (older ? page.firstMessageId === firstMessageId : page.lastMessageId === lastMessageId)) {
      throw new Error("Message cursor did not advance");
    }
    if (older) {
      const row = scroller.current?.querySelector(`[data-message-id="${firstMessageId}"]`);
      if (row) anchor.current = { row, top: row.getBoundingClientRect().top };
    }
    setPages((current) => {
      // The API only reports more rows in the requested direction. The reverse
      // cursor leads back to the current page, even after it leaves the window.
      if (older) {
        if (current[0].firstMessageId !== firstMessageId) return current;
        return [{ ...page, hasNewer: true }, ...current];
      }
      if (current[current.length - 1].lastMessageId !== lastMessageId) return current;
      return [...current, { ...page, hasMore: true }];
    });
  }

  function jumpToLatest() {
    if (!hasNewer) scroller.current?.scrollTo({ top: scroller.current.scrollHeight });
    else if (focusId !== null) navigate("/conversations/" + conversationId);
    else setPages([initial]);
  }

  const rows = useMemo(() => {
    const groups = pages.flatMap((page) => page.groups);
    let lastDate: string | null = null;
    return groups.map((group, index) => {
      const date = group.dateSeparator !== lastDate ? group.dateSeparator : null;
      if (date) lastDate = date;
      const next = groups[index + 1];
      const startsRun = date !== null || !sameSender(group, groups[index - 1]);
      const endsRun = !sameSender(group, next) || (next.dateSeparator !== null && next.dateSeparator !== lastDate);
      return (
        <MessageGroupView
          key={group.messages[0].id}
          group={group}
          date={date}
          showSender={!group.isFromMe && isGroup}
          startsRun={startsRun}
          endsRun={endsRun}
          nextInRun={endsRun ? undefined : next.messages[0]}
          focusId={focusId}
          onPreview={onPreview}
        />
      );
    });
  }, [pages, isGroup, focusId, onPreview]);

  if (!rows.length) return <EmptyState label="No messages in this conversation" />;
  return (
    <div className="thread">
      <section
        className="messages-view"
        ref={scroller}
        onScroll={({ currentTarget }) => updateScroll(currentTarget)}
        onLoadCapture={({ currentTarget: view, target }) => {
          if (!atBottom.current || photoFrame.current !== null || !(target instanceof HTMLImageElement)) return;
          if (!target.matches(".photos > .attachment-preview img")) return;
          photoFrame.current = requestAnimationFrame(() => {
            photoFrame.current = null;
            if (atBottom.current) view.scrollTop = view.scrollHeight;
          });
        }}
      >
        {hasMore && <LoadMore key={"before-" + firstMessageId} label="Load older messages" load={(signal) => load(true, signal)} />}
        {rows}
        {hasNewer && <LoadMore key={"after-" + lastMessageId} label="Load newer messages" load={(signal) => load(false, signal)} />}
      </section>
      {(away || hasNewer) && (
        <button
          className="icon-button jump-latest"
          title="Scroll to bottom"
          onClick={jumpToLatest}
        >
          <ArrowDown size={18} />
        </button>
      )}
    </div>
  );
}
