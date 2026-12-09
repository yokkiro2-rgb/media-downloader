import { create } from "zustand";
import type { EngineStatus, Job, Page, Preset, Settings, Snapshot } from "./types";

interface StudioState {
  page: Page;
  jobs: Record<string, Job>;
  presets: Preset[];
  settings: Settings | null;
  engine: EngineStatus | null;
  dataPath: string;
  version: string;
  historyRevision: number;
  inspectedJob: Job | null;
  playerJob: Job | null;
  settingsTarget: "theme" | null;
  showThemeStudio: () => void;
  clearSettingsTarget: () => void;
  inspectJob: (job: Job | null) => void;
  playJob: (job: Job | null) => void;
  navigate: (page: Page) => void;
  hydrate: (snapshot: Snapshot) => void;
  mergeQueue: (jobs: Job[]) => void;
  updateJob: (job: Job) => void;
  setEngine: (engine: EngineStatus) => void;
  setPresets: (presets: Preset[]) => void;
  setSettings: (settings: Settings, presets: Preset[]) => void;
}

function merge(existing: Record<string, Job>, incoming: Job[]) {
  return { ...Object.fromEntries(incoming.map(job => [job.id, job])), ...existing };
}

export const useStudio = create<StudioState>(set => ({
  page: "downloader",
  jobs: {},
  presets: [],
  settings: null,
  engine: null,
  dataPath: "",
  version: "",
  historyRevision: 0,
  inspectedJob: null,
  playerJob: null,
  settingsTarget: null,
  showThemeStudio: () => set({ page: "settings", settingsTarget: "theme" }),
  clearSettingsTarget: () => set({ settingsTarget: null }),
  inspectJob: inspectedJob => set({ inspectedJob }),
  playJob: playerJob => set({ playerJob }),
  navigate: page => set({ page }),
  hydrate: snapshot => set(state => ({
    jobs: merge(state.jobs, snapshot.queue),
    presets: snapshot.presets,
    settings: snapshot.settings,
    dataPath: snapshot.dataPath,
    version: snapshot.version,
  })),
  mergeQueue: queue => set(state => ({ jobs: merge(state.jobs, queue) })),
  updateJob: job => set(state => ({
    jobs: job.phase === "completed" && !state.jobs[job.id] ? state.jobs : { ...state.jobs, [job.id]: job },
    historyRevision: state.historyRevision + (job.phase === "completed" ? 1 : 0),
    inspectedJob: state.inspectedJob?.id === job.id ? job : state.inspectedJob,
    playerJob: state.playerJob?.id === job.id ? job : state.playerJob,
  })),
  setEngine: engine => set({ engine }),
  setPresets: presets => set({ presets }),
  setSettings: (settings, presets) => set({ settings, presets }),
}));
