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
    surface: "#dbe4f5", chrome: "#c4d3ee", panel: "#e9eff9", input: "#f7faff", text: "#0a1b3d",
    muted: "#44577a", line: "#7b90b6", accent: "#1b45c9", accentText: "#f7faff", signal: "#0a2b7d",
  }),
  signal: theme("Signal", false, {
    surface: "#e9ddd8", chrome: "#d9c8c2", panel: "#f3e9e4", input: "#fcf7f4", text: "#32191b",
    muted: "#654548", line: "#a97b78", accent: "#9e2932", accentText: "#fff6f4", signal: "#5d1b21",
  }),
  primary: theme("Primary", false, {
    surface: "#dde4ec", chrome: "#c8d4e2", panel: "#eaf0f6", input: "#f9fbfd", text: "#0f1d30",
    muted: "#42546a", line: "#7f91a7", accent: "#275781", accentText: "#f8fbff", signal: "#173d5c",
  }),
  midnight: theme("Midnight", true, {
    surface: "#06101f", chrome: "#0b1a2e", panel: "#101f35", input: "#081526", text: "#e4ecf8",
    muted: "#9aacc6", line: "#354d6b", accent: "#7aa2dc", accentText: "#06101f", signal: "#4f78b3",
  }),
  paper: theme("Paper", false, {
    surface: "#e7decd", chrome: "#d8cdb7", panel: "#f1e8d8", input: "#fbf5e8", text: "#2c281f",
    muted: "#5f5748", line: "#9d8d70", accent: "#5a4a33", accentText: "#fbf7ed", signal: "#3f3324",
  }),
};

const legacyLight = theme("Light", false, {
  surface: "#dce5f2", chrome: "#c7d5e8", panel: "#edf2f9", input: "#f8fbff", text: "#10213b",
  muted: "#485b75", line: "#8297b2", accent: "#255ca8", accentText: "#f9fcff", signal: "#173f72",
});
const legacyDark = theme("Dark", true, {
  surface: "#0b1524", chrome: "#101e31", panel: "#16263c", input: "#0d1a2c", text: "#e3ebf5",
  muted: "#9aabc0", line: "#3d5370", accent: "#79a0cf", accentText: "#07111f", signal: "#4f739f",
});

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
