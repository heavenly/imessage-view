import { useState } from "react";

interface AvatarProps {
  initial: string;
  imageUrl?: string | null;
  label: string;
}

export function Avatar({ initial, imageUrl, label }: AvatarProps) {
  const [failed, setFailed] = useState<string>();
  return (
    <div className="avatar" aria-label={label}>
      {imageUrl && failed !== imageUrl ? <img src={imageUrl} onError={() => setFailed(imageUrl)} alt="" loading="lazy" /> : <span>{initial || "?"}</span>}
    </div>
  );
}
