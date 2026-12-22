import { ChevronLeft } from "lucide-react";
import { useState } from "react";
import { Link } from "react-router-dom";

import type { ConversationInsights, ConversationShell } from "../api/types";
import type { AsyncState } from "../hooks/useAsync";
import { ContactDetails } from "../pages/ContactPage";
import { ActivityChart } from "./ActivityChart";
import { Avatar } from "./Avatar";
import { Modal } from "./Modal";
import { ErrorState, LoadingState } from "./StateViews";

interface Props {
  chat: ConversationShell;
  insights: AsyncState<ConversationInsights>;
  onClose: () => void;
}

export function ConversationDetails({ chat, insights, onClose }: Props) {
  const [contact, setContact] = useState<number | null>(null);
  const { data, error, isLoading } = insights;
  return (
    <Modal title={contact ? "Contact insights" : chat.contactName} onClose={onClose}>
      {contact ? (
        <>
          <button className="text-link" onClick={() => setContact(null)}><ChevronLeft size={16} /> Details</button>
          <ContactDetails id={String(contact)} />
        </>
      ) : (
        <div className="insights">
          {!chat.isGroup && chat.primaryContactId && (
            <button className="button" onClick={() => setContact(chat.primaryContactId)}>Contact insights</button>
          )}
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
                      onClick={() => setContact(person.contactId)}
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
