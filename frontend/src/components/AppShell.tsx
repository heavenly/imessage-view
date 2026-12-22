import { Archive, ArchiveRestore, MapPin, MessageCircle, Monitor, Moon, Search, Sun } from "lucide-react";
import { useEffect } from "react";
import { NavLink, Outlet, useLocation, useNavigate } from "react-router-dom";

import { useTheme } from "../theme/ThemeProvider";
import { ConversationsSidebar } from "./ConversationsSidebar";

export function AppShell() {
  const { mode, cycleMode } = useTheme();
  const { pathname } = useLocation();
  const navigate = useNavigate();
  const ThemeIcon = mode === "system" ? Monitor : mode === "dark" ? Moon : Sun;

  useEffect(() => {
    function focusSearch(event: KeyboardEvent) {
      if (!(event.metaKey || event.ctrlKey) || event.altKey || event.shiftKey || event.key.toLowerCase() !== "f") return;
      if (document.querySelector("dialog[open]")) return;
      event.preventDefault();
      const input = document.querySelector<HTMLInputElement>("#message-search") ?? document.querySelector<HTMLInputElement>("#sidebar-search");
      if (input?.offsetWidth) {
        input.focus();
        input.select();
      } else {
        navigate("/search");
      }
    }
    document.addEventListener("keydown", focusSearch);
    return () => document.removeEventListener("keydown", focusSearch);
  }, [navigate]);

  return (
    <div className={pathname === "/" ? "app-shell home" : "app-shell"}>
      <nav className="global-nav" aria-label="Primary">
        <NavLink to="/" title="Messages" className={pathname.startsWith("/conversations/") ? "active" : undefined}>
          <MessageCircle size={21} />
        </NavLink>
        <NavLink to="/search" title="Search"><Search size={21} /></NavLink>
        <NavLink to="/attachments" title="Attachments"><Archive size={21} /></NavLink>
        <NavLink to="/recovery" title="Attachment recovery"><ArchiveRestore size={21} /></NavLink>
        <NavLink to="/findmy" title="Find My"><MapPin size={21} /></NavLink>
        <button type="button" onClick={cycleMode} title={`Theme: ${mode}`}>
          <ThemeIcon size={21} />
        </button>
      </nav>
      {pathname !== "/findmy" && <ConversationsSidebar />}
      <Outlet />
    </div>
  );
}
