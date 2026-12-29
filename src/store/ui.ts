import { create } from "zustand";
import type { LiveEvent } from "@/bindings/LiveEvent";

export type Theme = "dark" | "light";

const THEME_KEY = "theme";
/** The stream can be busy for hours; keep only what fits on screen. */
const MAX_LIVE_EVENTS = 300;

interface UiState {
  theme: Theme;
  setTheme: (theme: Theme) => void;
  /** Latest stream events, by engagement. Not stored anywhere else. */
  live: Record<string, LiveEvent[]>;
  addLive: (id: string, events: LiveEvent[]) => void;
  followLog: boolean;
  setFollowLog: (follow: boolean) => void;
}

function savedTheme(): Theme {
  return localStorage.getItem(THEME_KEY) === "light" ? "light" : "dark";
}

export const useUi = create<UiState>()((set) => ({
  theme: savedTheme(),
  setTheme: (theme) => {
    localStorage.setItem(THEME_KEY, theme);
    set({ theme });
  },
  live: {},
  addLive: (id, events) =>
    set((state) => ({
      live: { ...state.live, [id]: [...(state.live[id] ?? []), ...events].slice(-MAX_LIVE_EVENTS) },
    })),
  followLog: true,
  setFollowLog: (followLog) => set({ followLog }),
}));
