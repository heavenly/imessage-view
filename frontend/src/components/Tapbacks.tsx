import { useId } from "react";

import type { Reaction } from "../api/types";

const ha = (
  <g>
    <rect x="5" y="7.4" width="7" height="3.6" rx="1.5" />
    <path d="M4.4 1.6C.8 1.6 1 9 2 13.8c.9 4.4 5 4.2 5.5-.3C8 8 7.8 1.6 4.4 1.6Z" />
    <path d="M12.4 1.3c-3.5 0-3.2 8-2.5 12.4.8 4.4 5.1 4.4 5.6 0 .5-5 .3-12.4-3.1-12.4Z" />
    <path fillRule="evenodd" d="M17 14C17.6 6.6 20.8 1.2 23.6 1.2c3.7 0 7 9.4 7 12.9 0 3.3-3.5 3.6-4.7.8l-.5-1.2h-4l-.6 1.2c-1.3 2.9-4.2 2.3-3.8-.9ZM22 11h2.8Q23.5 4 22 11Z" />
  </g>
);

const laugh = (
  <>
    {ha}
    <g transform="translate(4 17.4) scale(.76)">{ha}</g>
  </>
);

const emphasis = (
  <>
    <path d="M6 10.7c-.6-5.9 7.3-6.5 7.7-.6l.2 8.2c.1 4.6-5.3 5.1-6.2.6Z" />
    <path d="M17.6 5.8c.3-6.5 9.7-5.6 8.7 1l-2.4 10.3c-.9 4.2-6.7 3.8-6.7-.7Z" />
    <circle cx="11.2" cy="28" r="3.2" />
    <circle cx="19.9" cy="25.8" r="3.4" />
  </>
);

const question = (
  <>
    <path d="M5.6 9C6.5 3.5 11 1 16.7 1 23 1 27 4.7 27 10c0 6.9-6.9 7.7-7.8 10.1-1.6 4.5-7.6 2.8-7-1.5.7-5.2 7.4-5.7 7.4-9.1 0-3.2-5.6-3.5-6.8.3C11.4 14 5 13.2 5.6 9Z" />
    <circle cx="15.6" cy="27.7" r="3.5" />
  </>
);

function TapbackGlyph({ reaction }: { reaction: Reaction }) {
  const id = useId();
  if (!reaction.isTextual && reaction.glyph !== "‼") return reaction.glyph;

  const [highlight, color, edge] = reaction.isFromMe
    ? ["#fff", "#f2fcff", "#bce9ff"]
    : reaction.isHaha ? ["#e1faff", "#41d6ff", "#00a4ff"] : ["#fff4ea", "#ff9a7e", "#ff4938"];

  return (
    <svg viewBox="0 0 32 32" aria-hidden="true">
      <defs>
        <radialGradient id={id} cx="46%" cy="20%" r="82%">
          <stop stopColor={highlight} />
          <stop offset=".45" stopColor={color} />
          <stop offset="1" stopColor={edge} />
        </radialGradient>
      </defs>
      <g fill={`url(#${id})`} stroke={edge} strokeWidth=".85" strokeLinejoin="round">
        {reaction.isHaha ? laugh : reaction.glyph === "‼" ? emphasis : question}
      </g>
    </svg>
  );
}

export function Tapbacks({ reactions }: { reactions: Reaction[] }) {
  return (
    <div className="reactions" role="group" aria-label="Reactions">
      {reactions.map((reaction, i) => {
        const label = reaction.isFromMe ? "You " + reaction.title.toLowerCase() : reaction.title;
        return (
          <span
            key={i}
            className={reaction.isFromMe ? "tapback mine" : "tapback"}
            style={{ zIndex: reactions.length - i }}
            role="img"
            aria-label={label}
            title={label}
          >
            <TapbackGlyph reaction={reaction} />
          </span>
        );
      })}
    </div>
  );
}
