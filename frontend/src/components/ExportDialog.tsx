import { useState } from "react";

import type { ConversationShell } from "../api/types";
import { Avatar } from "./Avatar";
import { Modal } from "./Modal";

const scopes = { both: "Both sides", me: "My side", others: "Other side", selected: "Selected people" };

export function ExportDialog({ chat, onClose }: { chat: ConversationShell; onClose: () => void }) {
  const [scope, setScope] = useState("both");
  const people = [{ contactId: 0, name: "Me", initial: "M", hasPhoto: false }, ...chat.exportParticipants];
  const [selected, setSelected] = useState(() => people.map((person) => person.contactId));
  const params = new URLSearchParams({ scope });
  if (scope === "selected") {
    for (const id of selected) params.append(id ? "participant_id" : "include_me", id ? String(id) : "1");
  }
  function toggle(id: number) {
    setScope("selected");
    setSelected((current) => current.includes(id) ? current.filter((n) => n !== id) : [...current, id]);
  }

  return (
    <Modal title="Export messages" onClose={onClose}>
      <p>Download author, text and date/time as JSON. Reactions and attachment-only messages are skipped.</p>
      <div className="export-options">
        {Object.entries(scopes).map(([value, label]) => (
          <label key={value}>
            <input type="radio" name="scope" checked={scope === value} onChange={() => setScope(value)} />
            {label}
          </label>
        ))}
      </div>
      <div className="export-people">
        {people.map((person) => (
          <label key={person.contactId} className="person">
            <input type="checkbox" checked={selected.includes(person.contactId)} onChange={() => toggle(person.contactId)} />
            <Avatar initial={person.initial} label={person.name}
              imageUrl={person.hasPhoto ? `/contacts/${person.contactId}/photo` : null} />
            {person.name}
          </label>
        ))}
      </div>
      <footer className="modal-actions">
        {scope === "selected" && !selected.length ? "Select at least one person." :
          <a className="button primary" href={`/conversations/${chat.conversationId}/export?${params}`} download onClick={onClose}>
            Download JSON
          </a>}
      </footer>
    </Modal>
  );
}
