import { Channel, invoke } from "@tauri-apps/api/core";
import { toast } from "sonner";
import type { EngineStatus, Inspection, Input, Job, Preset, QueueEvent, Settings, Snapshot, Source, TaskRequest } from "./types";

export const api = {
  subscribe: (listener: (event: QueueEvent) => void) => {
    const channel = new Channel<QueueEvent>();
    channel.onmessage = listener;
    return invoke<Snapshot>("subscribe", { onEvent: channel });
  },
  inspect: (input: Input) => invoke<Inspection>("inspect", { input }),
  enqueue: (requests: TaskRequest[]) => invoke<Job[]>("enqueue", { requests }),
  cancel: (id: string) => invoke<Job>("cancel", { id }),
  retry: (id: string) => invoke<Job>("retry", { id }),
  history: (search: string, source: Source | null) => invoke<Job[]>("history", { search, source }),
  saveSettings: (settings: Settings) => invoke<Preset[]>("save_settings", { settings }),
  savePreset: (preset: Preset) => invoke<Preset[]>("save_preset", { preset }),
  deletePreset: (id: string) => invoke<Preset[]>("delete_preset", { id }),
  openResult: (id: string, reveal: boolean) => invoke<void>("open_result", { id, reveal }),
  logsWindow: () => invoke<void>("open_logs"),
  logs: () => invoke<string[]>("technical_logs"),
  engine: () => invoke<EngineStatus>("engine_status"),
  engineCheck: () => invoke<string>("engine_check"),
  engineUpdate: () => invoke<string>("engine_update"),
  engineRollback: () => invoke<void>("engine_rollback"),
  importPaths: (paths: string[]) => invoke<{ inputs: Input[]; skipped: number }>("import_paths", { paths }),
  hide: () => invoke<void>("hide_main"),
};

export function report(error: unknown) {
  toast.error(error instanceof Error ? error.message : String(error));
}
