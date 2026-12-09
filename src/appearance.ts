import { create } from "zustand";
import { createJSONStorage, persist, type StateStorage } from "zustand/middleware";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { api, report } from "./api";
import type { Settings } from "./types";

export const colorLabels = {
  surface: "Рабочая область", chrome: "Навигация", panel: "Панели", input: "Поля",
  text: "Текст", muted: "Вторичный текст", line: "Границы",
  accent: "Акцент", accentText: "Текст на акценте", signal: "Сигнал",
} as const;
type Color = keyof typeof colorLabels;
export type Theme = {
  name: string;
  dark: boolean;
  colors: Record<Color, string>;
  radius: number;
  density: number;
  font: number;
  motion: number;
};

function theme(name: string, dark: boolean, colors: Theme["colors"], radius = 0): Theme {
  return { name, dark, colors, radius, density: 100, font: 13, motion: 100 };
}

export const themes: Record<string, Theme> = {
  cobalt: theme("Cobalt", false, {
    surface: "#e9edfd", chrome: "#dce4ff", panel: "#f6f8ff", input: "#ffffff", text: "#101e4c",
    muted: "#46547b", line: "#8497d4", accent: "#1939d5", accentText: "#ffffff", signal: "#1939d5",
  }),
  signal: theme("Signal", false, {
    surface: "#f3ebe4", chrome: "#f0dcd2", panel: "#fff7ef", input: "#fffdf9", text: "#351e20",
    muted: "#6d4b4d", line: "#b28c87", accent: "#b5202a", accentText: "#ffffff", signal: "#b5202a",
  }),
  primary: theme("Primary", false, {
    surface: "#eceef5", chrome: "#dce2f1", panel: "#f8f9ff", input: "#ffffff", text: "#111b37",
    muted: "#47536d", line: "#8d9ab9", accent: "#173acb", accentText: "#ffffff", signal: "#c31e32",
  }),
  midnight: theme("Midnight", true, {
    surface: "#0d1426", chrome: "#141e37", panel: "#18243d", input: "#0f192d", text: "#ecf1ff",
    muted: "#a6b5d5", line: "#4b5c82", accent: "#96afff", accentText: "#101b39", signal: "#ff697b",
  }),
  paper: theme("Paper", false, {
    surface: "#eae4d7", chrome: "#e1dac9", panel: "#f5efe3", input: "#fff9ec", text: "#302d26",
    muted: "#625c4e", line: "#ada18d", accent: "#4b5541", accentText: "#ffffff", signal: "#923b32",
  }, 2),
};

const legacyLight = theme("Light", false, {
  surface: "#e7e8e5", chrome: "#d8dcd9", panel: "#f0f0ec", input: "#f8f8f5", text: "#202a30",
  muted: "#56636b", line: "#bbc3c2", accent: "#527588", accentText: "#f7fafb", signal: "#9c4540",
}, 4);
const legacyDark = theme("Dark", true, {
  surface: "#252a2d", chrome: "#202629", panel: "#2e3438", input: "#252b2e", text: "#e1e6e8",
  muted: "#a7b3b9", line: "#4a565c", accent: "#4d7185", accentText: "#f5fafc", signal: "#ec9a90",
}, 4);

export function legacyTheme(base: Settings["theme"]) {
  return base === "dark" || (base === "system" && matchMedia("(prefers-color-scheme: dark)").matches)
    ? legacyDark : legacyLight;
}

export const themeRanges = {
  radius: { label: "Скругление", min: 0, max: 10, unit: " px" },
  density: { label: "Плотность", min: 78, max: 125, unit: "%" },
  font: { label: "Размер шрифта", min: 11, max: 17, unit: " px" },
  motion: { label: "Анимация", min: 0, max: 125, unit: "%" },
} as const;

export function readTheme(input: unknown): Theme {
  if (!input || typeof input !== "object") throw new Error("В JSON нет темы.");
  const { version, theme: data } = input as { version?: unknown; theme?: Partial<Theme> };
  if (version !== 1 || !data || typeof data.name !== "string" || !data.name.trim() ||
      data.name.length > 48 || typeof data.dark !== "boolean" || !data.colors) {
    throw new Error("Неверный формат темы (ожидается JSON Theme Studio версии 1).");
  }
  const colors = {} as Theme["colors"];
  for (const key of Object.keys(colorLabels) as Color[]) {
    const value = data.colors[key];
    if (typeof value !== "string" || !/^#[\da-f]{6}$/i.test(value)) throw new Error(`Неверный цвет: ${colorLabels[key]}.`);
    colors[key] = value;
  }
  const values = {} as Pick<Theme, keyof typeof themeRanges>;
  for (const key of Object.keys(themeRanges) as (keyof typeof themeRanges)[]) {
    const value = data[key];
    const { min, max, label } = themeRanges[key];
    if (typeof value !== "number" || !Number.isInteger(value) || value < min || value > max) {
      throw new Error(`Неверное значение «${label}»: от ${min} до ${max}.`);
    }
    values[key] = value;
  }
  return { name: data.name.trim(), dark: data.dark, colors, ...values };
}

const variables = {
  surface: "--surface", chrome: "--chrome", panel: "--panel", input: "--input",
  text: "--text", muted: "--muted", line: "--line", accent: "--accent",
  accentText: "--accent-text", signal: "--signal",
} satisfies Record<Color, string>;

let nativeTheme: "light" | "dark" | null | undefined;

export function applyTheme(base: Settings["theme"], selected?: Theme) {
  const root = document.documentElement;
  root.dataset.theme = base;
  if (selected) root.dataset.studioTheme = selected.dark ? "dark" : "light";
  else delete root.dataset.studioTheme;
  for (const key of Object.keys(variables) as Color[]) {
    const value = selected?.colors[key];
    if (value) root.style.setProperty(variables[key], value);
    else root.style.removeProperty(variables[key]);
  }
  const setOrRemove = (name: string, value: string | undefined) => {
    if (value) root.style.setProperty(name, value);
    else root.style.removeProperty(name);
  };
  setOrRemove("--radius", selected ? `${selected.radius}px` : undefined);
  setOrRemove("--density", selected ? String(selected.density / 100) : undefined);
  setOrRemove("--ui-font", selected ? `${selected.font}px` : undefined);
  setOrRemove("--motion", selected ? String(selected.motion / 100) : undefined);

  const native = selected ? (selected.dark ? "dark" : "light") : base === "system" ? null : base;
  if (native !== nativeTheme) {
    nativeTheme = native;
    void getCurrentWindow().setTheme(native).catch(error => {
      nativeTheme = undefined;
      report(error);
    });
  }
}

export const defaultShortcuts = {
  palette: "KeyK", link: "KeyL", queue: "KeyJ", history: "KeyH",
  settings: "Comma", logs: "Shift+KeyL", focus: "Shift+KeyF",
};
export type Shortcut = keyof typeof defaultShortcuts;
export function shortcutCode(event: Pick<KeyboardEvent, "ctrlKey" | "altKey" | "metaKey" | "shiftKey" | "code">) {
  if (!event.ctrlKey || event.altKey || event.metaKey || !/^(Key[A-Z]|Digit[0-9]|Comma|Period)$/.test(event.code)) return "";
  return `${event.shiftKey ? "Shift+" : ""}${event.code}`;
}
export function shortcutLabel(value: string) {
  return value ? `Ctrl+${value.replace(/Key|Digit/g, "").replace("Comma", ",").replace("Period", ".")}` : "Не назначено";
}

export type Layout = {
  mode: "compact" | "default" | "advanced";
  collapsed: boolean;
  preview: boolean;
  queue: boolean;
  sidebar: number;
  inspector: number;
  focus: boolean;
};
export const defaultLayout: Layout = {
  mode: "default", collapsed: false, preview: true, queue: true, sidebar: 154, inspector: 350, focus: false,
};
export const layoutModes: Record<Layout["mode"], Partial<Layout>> = {
  compact: { mode: "compact", collapsed: true, preview: true, queue: false },
  default: defaultLayout,
  advanced: { mode: "advanced", collapsed: false, preview: true, queue: true, sidebar: 188, inspector: 420 },
};

interface Appearance {
  themeId: string;
  custom: Record<string, Theme>;
  preview: Theme | null;
  layout: Layout;
  shortcuts: typeof defaultShortcuts;
  favorites: string[];
  setTheme: (themeId: string) => void;
  setPreview: (preview: Theme | null) => void;
  saveTheme: (id: string, theme: Theme) => void;
  removeTheme: (id: string) => void;
  setLayout: (patch: Partial<Layout>) => void;
  setShortcuts: (shortcuts: typeof defaultShortcuts) => void;
  toggleFavorite: (path: string) => void;
}

let pendingWrite = Promise.resolve();
let queuedValue: string | null | undefined;
function writeAppearance(value: string | null) {
  if (queuedValue === value) return pendingWrite;
  queuedValue = value;
  pendingWrite = pendingWrite.then(() => api.saveAppearance(value)).catch(error => {
    if (queuedValue === value) queuedValue = undefined;
    report(error);
  });
  return pendingWrite;
}

const storage: StateStorage = {
  getItem: async () => {
    try {
      const value = await api.appearance();
      queuedValue = value;
      return value;
    } catch (error) { report(error); return null; }
  },
  setItem: (_name, value) => writeAppearance(value),
  removeItem: () => writeAppearance(null),
};

export const useAppearance = create<Appearance>()(persist(set => ({
  themeId: "legacy", custom: {}, preview: null, layout: defaultLayout, shortcuts: defaultShortcuts, favorites: [],
  setTheme: themeId => set({ themeId }),
  setPreview: preview => set({ preview }),
  saveTheme: (id, value) => set(state => ({ custom: { ...state.custom, [id]: value }, themeId: id })),
  removeTheme: id => set(state => ({
    custom: Object.fromEntries(Object.entries(state.custom).filter(([key]) => key !== id)),
    themeId: state.themeId === id ? "legacy" : state.themeId,
  })),
  setLayout: patch => set(state => ({ layout: { ...state.layout, ...patch } })),
  setShortcuts: shortcuts => set({ shortcuts }),
  toggleFavorite: path => set(state => {
    const value = path.trim();
    if (!value) return state;
    const exists = state.favorites.some(favorite => favorite.toLowerCase() === value.toLowerCase());
    const favorites = exists
      ? state.favorites.filter(favorite => favorite.toLowerCase() !== value.toLowerCase())
      : [...state.favorites, value].slice(0, 40);
    return { favorites };
  }),
}), {
  name: "media-downloader.workspace.v1",
  storage: createJSONStorage(() => storage),
  partialize: ({ themeId, custom, layout, shortcuts, favorites }) => ({ themeId, custom, layout, shortcuts, favorites }),
}));

export function useTheme() {
  return useAppearance(state => state.preview ?? state.custom[state.themeId] ?? themes[state.themeId]);
}
