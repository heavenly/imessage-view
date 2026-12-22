import { createContext, useContext, useEffect, useMemo, useState } from "react";

export type ThemeMode = "system" | "dark" | "light";

interface ThemeContextValue {
  mode: ThemeMode;
  setMode: (mode: ThemeMode) => void;
  cycleMode: () => void;
}

const ThemeContext = createContext<ThemeContextValue | null>(null);
const storageKey = "imessage-view-theme";
const modes: ThemeMode[] = ["system", "dark", "light"];

function readStoredTheme(): ThemeMode {
  const stored = window.localStorage.getItem(storageKey) ?? window.localStorage.getItem("theme");
  return modes.includes(stored as ThemeMode) ? (stored as ThemeMode) : "system";
}

export function ThemeProvider({ children }: { children: React.ReactNode }) {
  const [mode, setMode] = useState<ThemeMode>(readStoredTheme);

  useEffect(() => {
    window.localStorage.setItem(storageKey, mode);
    document.documentElement.dataset.theme = mode;
  }, [mode]);

  const value = useMemo(
    () => ({
      mode,
      setMode,
      cycleMode: () => setMode((current) => modes[(modes.indexOf(current) + 1) % modes.length]),
    }),
    [mode],
  );

  return <ThemeContext.Provider value={value}>{children}</ThemeContext.Provider>;
}

export function useTheme() {
  const value = useContext(ThemeContext);
  if (!value) {
    throw new Error("useTheme must be used inside ThemeProvider");
  }
  return value;
}
