export function LoadingState({ label = "Loading" }: { label?: string }) {
  return <div className="state-view">{label}</div>;
}

export function ErrorState({ error, label = "Could not load this view" }: { error: Error; label?: string }) {
  return (
    <div className="state-view state-view-error">
      <strong>{label}</strong>
      <span>{error.message}</span>
    </div>
  );
}

export function EmptyState({ label }: { label: string }) {
  return <div className="state-view">{label}</div>;
}
