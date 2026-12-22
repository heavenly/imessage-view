import { ChevronLeft, LocateFixed, Minus, Plus, RefreshCw } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { Link, useLocation } from "react-router-dom";

import { api } from "../api/client";
import type { FindMyResponse, FriendLocation } from "../api/types";
import { Avatar } from "../components/Avatar";
import { EmptyState, ErrorState, LoadingState } from "../components/StateViews";
import { useAsync } from "../hooks/useAsync";

interface Coordinates {
  latitude: number;
  longitude: number;
}

function project({ latitude, longitude }: Coordinates) {
  const lat = Math.max(-85.0511, Math.min(85.0511, latitude)) * Math.PI / 180;
  return { x: (longitude + 180) / 360, y: (1 - Math.asinh(Math.tan(lat)) / Math.PI) / 2 };
}

function miles(a: Coordinates, b: Coordinates) {
  const rad = Math.PI / 180;
  const h = Math.sin((b.latitude - a.latitude) * rad / 2) ** 2 +
    Math.cos(a.latitude * rad) * Math.cos(b.latitude * rad) * Math.sin((b.longitude - a.longitude) * rad / 2) ** 2;
  return 2 * 3958.76 * Math.asin(Math.sqrt(Math.min(1, h)));
}

function distanceLabel(distance: number) {
  return distance < 0.1 ? Math.round(distance * 5280) + " ft" : distance.toFixed(distance < 10 ? 1 : 0) + " mi";
}

export function FindMyPage() {
  const { state } = useLocation();
  const [revision, setRevision] = useState(0);
  const { data, error, isLoading } = useAsync(api.findMy, [revision]);
  const refresh = () => setRevision((n) => n + 1);

  const back = (
    <Link className="text-link" to={state?.from ?? "/"} title="Back to messages" aria-label="Back to messages">
      <ChevronLeft size={24} />
    </Link>
  );
  if (isLoading || !data) return (
    <main className="main-panel">
      <header className="page-header horizontal">{back}<h2>Find My</h2></header>
      {error ? <ErrorState error={error} /> : <LoadingState label="Loading Find My…" />}
    </main>
  );

  return <LocationView data={data} refresh={refresh} back={back} />;
}

function LocationView({ data, refresh, back }: { data: FindMyResponse; refresh: () => void; back: React.ReactNode }) {
  const [selected, setSelected] = useState<FriendLocation | null>(null);
  const [current, setCurrent] = useState<Coordinates | null>(null);
  const [locateError, setLocateError] = useState("");
  const [centerOnMe, setCenterOnMe] = useState(false);

  function locate() {
    if (!navigator.geolocation) {
      setLocateError("This browser cannot provide your location.");
      return;
    }
    navigator.geolocation.getCurrentPosition(({ coords }) => {
      setLocateError("");
      setCurrent(coords);
      setSelected(null);
      setCenterOnMe(true);
    }, () => setLocateError("Current location unavailable."), { timeout: 8000, maximumAge: 30000 });
  }

  function select(person: FriendLocation) {
    setCenterOnMe(false);
    setSelected(person);
  }

  const people = data.locations.map((person) => ({ person, distance: current ? miles(current, person) : 0 }));
  if (current) people.sort((a, b) => a.distance - b.distance);

  return (
    <main className="find-my">
      <aside>
        <header className="page-header horizontal">
          {back}
          <div><h2>Find My</h2><small>{data.updatedAt}</small></div>
          <button className="icon-button" title="Refresh" onClick={refresh}><RefreshCw size={18} /></button>
        </header>
        {!data.isConfigured && <p>Find My is not configured. Start the server with <code>--findmy-key</code> and the path to your saved key.</p>}
        {data.errorMessage && <p role="alert">{data.errorMessage}</p>}
        {locateError && <p role="alert">{locateError}</p>}
        {people.map(({ person, distance }) => (
          <button key={person.handle} className="person" aria-pressed={selected === person} onClick={() => select(person)}>
            <Avatar initial={person.initial} imageUrl={person.photo_url} label={person.display_name} />
            <span>
              <strong>{person.display_name}</strong>
              <small>{person.location_label} · {person.relative_time}</small>
            </span>
            <small>{current ? distanceLabel(distance) : person.accuracy_label}</small>
          </button>
        ))}
      </aside>
      {people.length ? (
        <MapView
          locations={data.locations}
          selected={selected}
          current={current}
          centerOnMe={centerOnMe}
          select={select}
          locate={locate}
        />
      ) : <EmptyState label="No current friend locations loaded." />}
    </main>
  );
}

interface MapProps {
  locations: FriendLocation[];
  selected: FriendLocation | null;
  current: Coordinates | null;
  centerOnMe: boolean;
  select: (person: FriendLocation) => void;
  locate: () => void;
}

function MapView({ locations, selected, current, centerOnMe, select, locate }: MapProps) {
  const map = useRef<HTMLDivElement>(null);
  const drag = useRef<{ x: number; y: number } | null>(null);
  const [size, setSize] = useState({ width: 0, height: 0 });
  const [view, setView] = useState<{ x: number; y: number; zoom: number } | null>(null);

  useEffect(() => {
    const observer = new ResizeObserver(([entry]) => setSize(entry.contentRect));
    observer.observe(map.current!);
    return () => observer.disconnect();
  }, []);

  const { width, height } = size;
  useEffect(() => {
    if (!width || !height) return;
    const points = locations.map(project);
    const xs = points.map((point) => point.x);
    const ys = points.map((point) => point.y);
    const dx = Math.max(...xs) - Math.min(...xs);
    const dy = Math.max(...ys) - Math.min(...ys);
    const fit = Math.min((width - 100) / Math.max(dx, 0.00001), (height - 120) / Math.max(dy, 0.00001));
    setView({
      x: Math.min(...xs) + dx / 2,
      y: Math.min(...ys) + dy / 2,
      zoom: Math.min(15, Math.floor(Math.log2(Math.max(4, fit / 256)))),
    });
  }, [locations, width, height]);

  useEffect(() => {
    const target = centerOnMe ? current : selected;
    if (target) setView((v) => ({ ...project(target), zoom: Math.max(14, v?.zoom ?? 0) }));
  }, [selected, current, centerOnMe]);

  function zoomBy(delta: number, x = 0, y = 0) {
    if (!view) return;
    const zoom = Math.max(2, Math.min(18, view.zoom + delta));
    const shift = (2 ** -view.zoom - 2 ** -zoom) / 256;
    setView({ x: view.x + x * shift, y: view.y + y * shift, zoom });
  }

  const count = 2 ** (view?.zoom ?? 0);
  const scale = count * 256;
  const left = (view?.x ?? 0) * scale - width / 2;
  const top = (view?.y ?? 0) * scale - height / 2;
  function position(coords: Coordinates) {
    const point = project(coords);
    return { left: point.x * scale - left, top: point.y * scale - top };
  }

  const tiles = [];
  if (view) {
    for (let x = Math.floor(left / 256); x * 256 < left + width; x++) {
      for (let y = Math.max(0, Math.floor(top / 256)); y < count && y * 256 < top + height; y++) {
        const path = `${view.zoom}/${((x % count) + count) % count}/${y}`;
        tiles.push(<img
          className="map-tile"
          key={path + ":" + x}
          src={"https://tile.openstreetmap.org/" + path + ".png"}
          alt=""
          style={{ left: x * 256 - left, top: y * 256 - top }}
        />);
      }
    }
  }

  return (
    <div
      className="map"
      ref={map}
      onWheel={(event) => {
        const rect = event.currentTarget.getBoundingClientRect();
        zoomBy(event.deltaY < 0 ? 1 : -1, event.clientX - rect.left - width / 2, event.clientY - rect.top - height / 2);
      }}
      onPointerDown={(event) => {
        if (event.target !== event.currentTarget || !view) return;
        event.currentTarget.setPointerCapture(event.pointerId);
        drag.current = { x: view.x + event.clientX / scale, y: view.y + event.clientY / scale };
      }}
      onPointerMove={(event) => {
        if (!drag.current || !view) return;
        setView({ ...view, x: drag.current.x - event.clientX / scale, y: drag.current.y - event.clientY / scale });
      }}
      onLostPointerCapture={() => { drag.current = null; }}
    >
      {tiles}
      {view && locations.map((person) => (
        <button key={person.handle} className="map-pin" style={position(person)}
          title={person.display_name} onClick={() => select(person)}>
          <Avatar label={person.display_name} initial={person.initial} imageUrl={person.photo_url} />
        </button>
      ))}
      {view && current && <span className="current-pin" style={position(current)} />}
      <div className="map-controls">
        <button className="icon-button" title="Zoom in" onClick={() => zoomBy(1)}><Plus size={19} /></button>
        <button className="icon-button" title="Zoom out" onClick={() => zoomBy(-1)}><Minus size={19} /></button>
        <button className="icon-button" title="Jump to current location" onClick={locate}><LocateFixed size={19} /></button>
      </div>
      {selected && <div className="map-card">
        <strong>{selected.display_name}</strong>
        <span>{selected.motion_state} · {selected.relative_time}</span>
        <span>{selected.location_label}</span>
      </div>}
      <a className="attribution" href="https://www.openstreetmap.org/copyright" target="_blank" rel="noreferrer">© OpenStreetMap contributors</a>
    </div>
  );
}
