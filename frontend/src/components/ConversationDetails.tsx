import { ChevronLeft, ChevronRight, Paperclip, UserRound } from "lucide-react";
import { useState } from "react";
import { Link } from "react-router-dom";

import { api } from "../api/client";
import type { Attachment, ConversationInsights, ConversationShell, ListedAttachment } from "../api/types";
import { useAsync, type AsyncState } from "../hooks/useAsync";
import { ContactDetails } from "../pages/ContactPage";
import { ActivityChart } from "./ActivityChart";
import { AttachmentCard } from "./AttachmentCard";
import { Avatar } from "./Avatar";
import { LoadMore } from "./LoadMore";
import { MediaPreviewModal } from "./MediaPreviewModal";
import { Modal } from "./Modal";
import { EmptyState, ErrorState, LoadingState } from "./StateViews";

interface Props {
  chat: ConversationShell;
  insights: AsyncState<ConversationInsights>;
  onClose: () => void;
}

export function ConversationDetails({ chat, insights, onClose }: Props) {
  const [section, setSection] = useState<"files" | number | null>(null);
  const title = section === "files" ? "Attachments" : section !== null ? "Contact insights" : chat.contactName;
  const { data, error, isLoading } = insights;
  return (
    <Modal title={title} onClose={onClose}>
      {section !== null ? (
        <>
          <button className="text-link" onClick={() => setSection(null)}><ChevronLeft size={16} /> Details</button>
          {section === "files" ? <ConversationFiles id={chat.conversationId} /> : <ContactDetails id={String(section)} />}
        </>
      ) : (
        <div className="insights">
          <div className="detail-links">
            <button onClick={() => setSection("files")}>
              <Paperclip size={18} /> Attachments
              {data && <small>{data.attachmentCount.toLocaleString()}</small>}
              <ChevronRight size={16} />
            </button>
            {!chat.isGroup && chat.primaryContactId && (
              <button onClick={() => setSection(chat.primaryContactId)}>
                <UserRound size={18} /> Contact insights
                <ChevronRight size={16} />
              </button>
            )}
          </div>
          {isLoading && <LoadingState />}
          {error && <ErrorState error={error} />}
          {data && (
            <>
              <section>
                <h3>Message activity · Last 90 days</h3>
                <div className="calendar">
                  <div className="axis">
                    <span />
                    {data.contributionGraph.weekdayLabels.map((day) => <span key={day}>{day}</span>)}
                  </div>
                  {data.contributionGraph.weeks.map((week, index) => (
                    <div key={index}>
                      <span>{week.monthLabel}</span>
                      {week.days.map((day, i) => day ? (
                        <span
                          key={day.date}
                          className="day"
                          data-level={day.level}
                          title={`${day.date} · ${day.sent} sent, ${day.received} received`}
                        />
                      ) : <span key={i} />)}
                    </div>
                  ))}
                </div>
                <dl>
                  {data.conversationStartedAt && <>
                    <dt>Chat started</dt><dd>{data.conversationStartedAt}<br /><small>{data.conversationStartedAgo}</small></dd>
                  </>}
                  {data.avgTimeBetween && <><dt>Avg. time between messages</dt><dd>{data.avgTimeBetween}</dd></>}
                  {data.avgTheirResponse && <><dt>Their avg. reply</dt><dd>{data.avgTheirResponse}</dd></>}
                  {data.avgMyResponse && <><dt>Your avg. reply</dt><dd>{data.avgMyResponse}</dd></>}
                </dl>
              </section>
              {data.hourlyStats.length > 0 &&
                <section><h3>Active hours</h3><ActivityChart bars={data.hourlyStats} /></section>}
              {chat.isGroup && (
                <section>
                  <h3>Participants · {chat.participantCount}</h3>
                  {data.groupParticipantStats.map((person, i) => (
                    <button
                      key={i}
                      className="person"
                      disabled={!person.contactId}
                      onClick={() => setSection(person.contactId)}
                    >
                      <Avatar initial={person.initial} label={person.name}
                        imageUrl={person.hasPhoto ? `/contacts/${person.contactId}/photo` : null} />
                      <strong>{person.name}</strong>
                      <small>{person.messageCount} msgs · {person.percentage}%</small>
                    </button>
                  ))}
                </section>
              )}
              {data.reactionHighlights.length > 0 && (
                <section>
                  <h3>Top reactions</h3>
                  {data.reactionHighlights.map((item) => (
                    <Link
                      key={item.title}
                      className="moment"
                      to={`/conversations/${chat.conversationId}?focus=${item.messageId}`}
                      onClick={onClose}
                    >
                      <strong>{item.glyph} {item.title} · {item.metric}</strong>
                      <small>{item.senderName}: {item.preview}</small>
                    </Link>
                  ))}
                </section>
              )}
            </>
          )}
        </div>
      )}
    </Modal>
  );
}

function ConversationFiles({ id }: { id: number }) {
  const [preview, setPreview] = useState<Attachment | null>(null);
  const { data, error } = useAsync((signal) => api.conversationAttachments(id, 0, signal), [id]);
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
          <AttachmentCard key={file.id} attachment={file} onPreview={setPreview} />
        ))}
      </div>
      {data.hasMore && !done && (
        <LoadMore key={page} label="More attachments" load={async (signal) => {
          const next = await api.conversationAttachments(id, page, signal);
          setMore((current) => [...current, ...next.attachments]);
          setPage(next.page + 1);
          setDone(!next.hasMore);
        }} />
      )}
      {preview && <MediaPreviewModal attachment={preview} onClose={() => setPreview(null)} />}
    </section>
  );
}
