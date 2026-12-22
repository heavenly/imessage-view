import { Search, X } from "lucide-react";
import { useEffect, useRef, useState } from "react";

import { api } from "../api/client";
import { useDebouncedValue } from "../hooks/useAsync";

const filters = {
  from: "Sender or me",
  in: "Conversation",
  has: "Link or attachment",
  before: "Through YYYY-MM-DD",
  after: "From YYYY-MM-DD",
};

export function useSearchQuery(value: string) {
  const incomplete = /(?:^|\s)(from|in|has|before|after):$/i.test(value);
  return useDebouncedValue(incomplete ? "" : value.trim(), 300);
}

interface Props {
  id: string;
  value: string;
  onChange: (value: string) => void;
  autoFocus?: boolean;
}

export function SearchField({ id, value, onChange, autoFocus }: Props) {
  const input = useRef<HTMLInputElement>(null);
  const [open, setOpen] = useState(false);
  const [selected, setSelected] = useState(-1);
  const [matches, setMatches] = useState<string[]>([]);
  const chips: string[] = [];
  let text = value;
  for (;;) {
    const chip = text.match(/^((?:from|in):"(?:[^"]|"")*"|from:me|has:\w+)\s+/i);
    if (!chip) break;
    chips.push(chip[1]);
    text = text.slice(chip[0].length);
  }

  const match = text.match(/(?:^|\s)(from|in|has):(?:"([^"]*)|([^\s"]*))$/i);
  const filter = match?.[1].toLowerCase();
  const term = match?.[2] ?? match?.[3] ?? "";
  const word = text.match(/\S*$/)![0];
  const options = filter
    ? matches.map((name) => [filter, name])
    : Object.entries(filters).filter(([key]) => key.startsWith(word.toLowerCase()));
  const visible = open && options.length > 0;

  useEffect(() => {
    setMatches([]);
    if (!open || !filter) return;
    const controller = new AbortController();
    const timer = window.setTimeout(() => {
      api.suggestions(filter, term, controller.signal)
        .then((values) => { if (!controller.signal.aborted) setMatches(values); })
        .catch(() => { if (!controller.signal.aborted) setMatches([]); });
    }, 100);
    return () => {
      window.clearTimeout(timer);
      controller.abort();
    };
  }, [filter, term, open]);

  useEffect(() => {
    document.getElementById(id + "-option-" + selected)?.scrollIntoView({ block: "nearest" });
  }, [id, selected]);

  function update(tokens: string[], rest: string, show: boolean) {
    onChange([...tokens, rest].join(" "));
    setSelected(-1);
    setOpen(show);
  }

  function choose(index: number) {
    const [key, label] = options[index];
    if (!match) {
      update(chips, text.slice(0, text.length - word.length) + key + ":", true);
      return;
    }
    const exact = key === "in" || (key === "from" && label !== "me");
    const token = key + ":" + (exact ? '"' + label.replace(/"/g, '""') + '"' : label);
    const rest = chips.filter((chip) => key === "has" ? chip !== token : !chip.startsWith(key + ":"));
    const prefix = text.slice(0, match.index).trimEnd();
    update([...rest, token], prefix ? prefix + " " : "", false);
  }

  return (
    <div className="search-field">
      <Search size={17} />
      <div className="search-editor">
        {chips.map((chip, index) => (
          <button
            key={index}
            className="token"
            title={"Remove " + chip}
            onClick={() => {
              input.current?.focus();
              update(chips.filter((_, i) => i !== index), text, false);
            }}
          >
            <span>{chip.replace(/^(\w+:)"(.*)"$/, "$1$2").replace(/""/g, '"')}</span><X size={13} />
          </button>
        ))}
        <input
          id={id}
          ref={input}
          role="combobox"
          type="search"
          value={text}
          autoFocus={autoFocus}
          autoComplete="off"
          spellCheck={false}
          placeholder={chips.length ? "" : "Search"}
          aria-label="Search conversations and messages"
          aria-autocomplete="list"
          aria-expanded={visible}
          aria-controls={id + "-options"}
          aria-activedescendant={visible && selected >= 0 ? id + "-option-" + selected : undefined}
          onFocus={() => setOpen(true)}
          onBlur={() => { setOpen(false); setSelected(-1); }}
          onClick={(event) => setOpen(event.currentTarget.selectionStart === text.length)}
          onChange={({ target }) => update(chips, target.value, target.selectionStart === target.value.length)}
          onKeyDown={(event) => {
            if (event.nativeEvent.isComposing) return;
            if (event.key === "Backspace" && !text && chips.length) {
              event.preventDefault();
              update(chips.slice(0, -1), "", false);
            } else if (event.key === "Escape" && open) {
              event.preventDefault();
              setOpen(false);
            } else if (visible && (event.key === "ArrowDown" || event.key === "ArrowUp")) {
              event.preventDefault();
              const next = event.key === "ArrowDown" ? selected + 1 : Math.max(0, selected) - 1;
              setSelected((next + options.length) % options.length);
            } else if (visible && (event.key === "Enter" || (event.key === "Tab" && !event.shiftKey))) {
              const exact = matches.findIndex((name) => name.toLowerCase() === term.toLowerCase());
              const index = selected >= 0 ? selected : event.key === "Tab" && text ? 0 : exact;
              if (options[index]) {
                event.preventDefault();
                choose(index);
              } else {
                setOpen(false);
              }
            }
          }}
        />
      </div>
      {value && <button className="clear-search" title="Clear search" onClick={() => {
        input.current?.focus();
        update([], "", false);
      }}><X size={15} /></button>}
      {visible && (
        <div id={id + "-options"} className="suggestions" role="listbox" aria-label="Search filters">
          {options.map(([key, label], index) => (
            <div
              id={id + "-option-" + index}
              key={key + label}
              role="option"
              aria-selected={index === selected}
              onMouseDown={(event) => event.preventDefault()}
              onMouseMove={() => setSelected(index)}
              onClick={() => choose(index)}
            >
              <strong>{key}:</strong> {label}
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
