interface Tab {
  id: string;
  label: string;
}

export function Tabs({
  tabs,
  active,
  onChange,
}: {
  tabs: Tab[];
  active: string;
  onChange: (id: string) => void;
}) {
  return (
    <div className="tabs" role="tablist">
      {tabs.map((tab) => (
        <button
          key={tab.id}
          type="button"
          className={tab.id === active ? "active" : ""}
          onClick={() => onChange(tab.id)}
          role="tab"
          aria-selected={tab.id === active}
        >
          {tab.label}
        </button>
      ))}
    </div>
  );
}
