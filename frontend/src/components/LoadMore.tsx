import { useEffect, useRef, useState } from "react";

export function LoadMore({ label, load }: { label: string; load: (signal: AbortSignal) => Promise<void> }) {
  const ref = useRef<HTMLButtonElement>(null);
  const [status, setStatus] = useState<"idle" | "loading" | "error">("idle");

  useEffect(() => {
    if (status !== "idle") return;
    const observer = new IntersectionObserver(([entry]) => {
      if (entry.isIntersecting) setStatus("loading");
    });
    observer.observe(ref.current!);
    return () => observer.disconnect();
  }, [status]);

  useEffect(() => {
    if (status !== "loading") return;
    const controller = new AbortController();
    load(controller.signal).catch(() => {
      if (!controller.signal.aborted) setStatus("error");
    });
    return () => controller.abort();
  }, [status]);

  return (
    <button className="load-more" ref={ref} disabled={status === "loading"} onClick={() => setStatus("loading")}>
      {status === "loading" ? "Loading…" : status === "error" ? "Try again" : label}
    </button>
  );
}
