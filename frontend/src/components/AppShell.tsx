import { useEffect } from "react";
import { Outlet, useLocation, useNavigate } from "react-router-dom";

import { ConversationsSidebar } from "./ConversationsSidebar";

export function AppShell() {
  const { pathname, state } = useLocation();
  const navigate = useNavigate();

  useEffect(() => {
    const input = document.querySelector<HTMLInputElement>("#sidebar-search");
    if (state?.focusSearch) input?.focus();

    function focusSearch(event: KeyboardEvent) {
      if (!(event.metaKey || event.ctrlKey) || event.altKey || event.shiftKey || event.key.toLowerCase() !== "f") return;
      if (document.querySelector("dialog[open]")) return;
      event.preventDefault();
      if (input?.offsetWidth) {
        input.focus();
        input.select();
      } else {
        navigate("/", { state: { focusSearch: true } });
      }
    }
    document.addEventListener("keydown", focusSearch);
    return () => document.removeEventListener("keydown", focusSearch);
  }, [navigate, pathname, state]);

  return (
    <div className={pathname === "/" ? "app-shell home" : "app-shell"}>
      {pathname !== "/findmy" && <ConversationsSidebar />}
      <Outlet />
    </div>
  );
}
