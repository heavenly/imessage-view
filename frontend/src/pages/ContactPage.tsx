import { ChevronLeft } from "lucide-react";
import { Link, useParams } from "react-router-dom";

import { api } from "../api/client";
import type { ContactMoment } from "../api/types";
import { ActivityChart } from "../components/ActivityChart";
import { Avatar } from "../components/Avatar";
import { ErrorState, LoadingState } from "../components/StateViews";
import { useAsync } from "../hooks/useAsync";

export function ContactPage() {
  const { contactId } = useParams();
  return (
    <main className="main-panel page-panel">
      <div className="contact-page">
        <ContactDetails id={contactId!} />
      </div>
    </main>
  );
}

function Moments({ title, rows, chat }: { title: string; rows: ContactMoment[]; chat: string }) {
  return (
    <section>
      <h3>{title}</h3>
      {rows.length === 0 && <p className="muted">No highlights yet.</p>}
      {rows.map((item) => (
        <Link className="moment" key={item.label + item.messageId} to={chat + "?focus=" + item.messageId}>
          <strong>{item.label}</strong>
          <small>{[item.detail, item.date].filter(Boolean).join(" · ")}</small>
        </Link>
      ))}
    </section>
  );
}

export function ContactDetails({ id }: { id: string }) {
  const { data, isLoading, error } = useAsync((signal) => api.contact(id, signal), [id]);
  if (error) return <ErrorState error={error} label="Could not load contact insights" />;
  if (isLoading || !data) return <LoadingState label="Loading contact insights…" />;

  return (
    <div className="insights">
      <div className="person">
        <Avatar initial={data.contactInitial} label={data.contactName} imageUrl={data.hasPhoto ? `/contacts/${id}/photo` : null} />
        <div><h2>{data.contactName}</h2><small>{data.contactHandle}</small></div>
      </div>
      <Link className="text-link" to={data.conversationLink ?? "/"}>
        <ChevronLeft size={16} /> Back to messages
      </Link>
      {data.conversationLink ? (
        <>
          <Moments title="Inside jokes" rows={data.insideJokes} chat={data.conversationLink} />
          <Moments title="Shared firsts" rows={data.sharedFirsts} chat={data.conversationLink} />
          <Moments title="Marathon chats" rows={data.marathons} chat={data.conversationLink} />
          <section>
            <h3>Messages</h3>
            <dl>
              <dt>Sent</dt><dd>{data.sentCount.toLocaleString()} · {data.sentRatio}</dd>
              <dt>Received</dt><dd>{data.receivedCount.toLocaleString()} · {data.receivedRatio}</dd>
              <dt>First message</dt><dd>{data.firstMessage}</dd>
              <dt>Last message</dt><dd>{data.lastMessage}</dd>
              <dt>Longest mutual streak</dt><dd>{data.longestStreak} {data.streakLabel}</dd>
            </dl>
          </section>
          <section>
            <h3>Weekday activity</h3>
            <ActivityChart bars={data.dayBars} />
          </section>
          <section>
            <h3>Who starts the conversation</h3>
            <small>After a four-hour gap</small>
            <dl>
              <dt>You</dt><dd>{data.myStarts} · {data.myInitiativeLabel}</dd>
              <dt>They do</dt><dd>{data.theirStarts} · {data.theirInitiativeLabel}</dd>
            </dl>
            <div className="ratio"><div style={{ width: data.myInitiativePct + "%" }} /></div>
            <p>{data.initiativeSummary}</p>
          </section>
          <section>
            <h3>Reactions</h3>
            <dl>
              <dt>Your reactions</dt><dd>{data.myReactions}</dd>
              <dt>Their reactions</dt><dd>{data.theirReactions}</dd>
            </dl>
          </section>
          <section>
            <h3>Message trend · {data.trendLabel}</h3>
            <p>{data.trendSummary}</p>
          </section>
        </>
      ) : <p>No one-on-one conversation with this contact.</p>}
    </div>
  );
}
