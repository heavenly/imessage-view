import type { ActivityBar } from "../api/types";

export function ActivityChart({ bars }: { bars: ActivityBar[] }) {
  return (
    <div className="activity-chart">
      {bars.map((bar, index) => (
        <div key={bar.label} title={`${bar.label}: ${bar.count} messages`}>
          <div className="bar-track">
            <div className={bar.isPeak ? "bar peak" : "bar"} style={{ height: bar.pct + "%" }} />
          </div>
          <small>{bars.length <= 7 || index % 6 === 0 ? bar.label : ""}</small>
        </div>
      ))}
    </div>
  );
}
