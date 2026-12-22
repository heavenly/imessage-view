import { useState } from "react";
import { Download } from "lucide-react";

import type { Attachment } from "../api/types";
import { Modal } from "./Modal";

export function MediaPreviewModal({
  attachment,
  onClose,
}: {
  attachment: Attachment;
  onClose: () => void;
}) {
  const [failed, setFailed] = useState(false);
  return (
    <Modal title={attachment.displayName} onClose={onClose}>
      <div className="media-preview">
        {failed ? <p>Preview unavailable. Download the original file to view it.</p> : attachment.isVideo ? (
          <video src={attachment.previewUrl} controls autoPlay onError={() => setFailed(true)} />
        ) : (
          <img src={attachment.previewUrl} alt={attachment.displayName} onError={() => setFailed(true)} />
        )}
      </div>
      <footer className="modal-actions">
        <a className="button" href={attachment.downloadUrl} download>
          <Download size={16} />
          Download
        </a>
      </footer>
    </Modal>
  );
}
