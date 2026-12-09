import * as ContextMenu from "@radix-ui/react-context-menu";
import { ArrowUpRight, Check, Clock3, Copy, Ellipsis, FolderOpen, ListMusic, PanelRight, Play, RotateCcw, X } from "lucide-react";
import { useState } from "react";
import { api, copyResultPath, report } from "../api";
import { useStudio } from "../store";
import type { Job, Phase, Source } from "../types";
import { Button, Menu, MenuItem } from "./controls";
import { formatNames } from "./output";

export const sourceNames: Record<Source, string> = { youTube: "YouTube", soundCloud: "SoundCloud", local: "Локальный файл" };
export const phaseNames: Record<Phase, string> = {
  queued: "В очереди", preparing: "Подготовка", downloading: "Скачивание", converting: "Конвертация",
  saving: "Сохранение", completed: "Готово", failed: "Ошибка", cancelled: "Отменено", interrupted: "Прервано",
};

export function timecode(seconds: number | null) {
  if (seconds === null || !Number.isFinite(seconds)) return "—";
  const total = Math.max(0, Math.floor(seconds));
  const min = Math.floor(total / 60) % 60;
  const sec = total % 60;
  const hours = Math.floor(total / 3600);
  return `${hours ? `${hours}:` : ""}${String(min).padStart(2, "0")}:${String(sec).padStart(2, "0")}`;
}

export function size(bytes: number | null) {
  if (bytes === null || !Number.isFinite(bytes)) return "—";
  const unit = bytes >= 1024 ** 3 ? [1024 ** 3, "ГБ"] as const
    : bytes >= 1024 ** 2 ? [1024 ** 2, "МБ"] as const
      : bytes >= 1024 ? [1024, "КБ"] as const : [1, "Б"] as const;
  return `${(bytes / unit[0]).toLocaleString("ru", { maximumFractionDigits: 1 })} ${unit[1]}`;
}

export function resultFormat(job: Job) {
  return job.outputPath?.split(".").at(-1)?.toUpperCase() ?? formatNames[job.format];
}

export function JobTable({ jobs, history = false, compact = false, groupBy }: {
  jobs: Job[]; history?: boolean; compact?: boolean; groupBy?: (job: Job) => string;
}) {
  const selected = useStudio(state => state.inspectedJob?.id);
  const [busy, setBusy] = useState<string[]>([]);
  const run = async (id: string, action: () => Promise<unknown>) => {
    setBusy(items => [...items, id]);
    try { await action(); } catch (error) { report(error); }
    finally { setBusy(items => items.filter(item => item !== id)); }
  };
  if (!jobs.length) return <div className="empty-table">
    {history ? <Clock3 /> : <ListMusic />}
    <span>{history ? "Подходящих файлов нет." : "Очередь пуста."}</span>
    {!history && <small>Найди медиа по ссылке или перетащи файл.</small>}
  </div>;
  const groups = new Map<string, { job: Job; index: number }[]>();
  jobs.forEach((job, index) => {
    const key = groupBy?.(job) ?? "";
    if (!groups.has(key)) groups.set(key, []);
    groups.get(key)?.push({ job, index });
  });
  return (
    <div className={`table-scroll ${compact ? "compact" : ""}`}>
      <table className="job-table">
        <thead><tr>
          <th className="row-index">#</th><th>Название / источник</th><th>Формат</th>
          {history ? <th>Сохранено</th> : <th>Прогресс</th>}
          <th>Размер</th>
          {!history && <th>Скорость / ETA</th>}
          <th>Состояние</th><th className="row-actions">Действия</th>
        </tr></thead>
        {[...groups].map(([group, entries]) => <tbody key={group}>
          {group && <tr className="job-group"><th colSpan={history ? 7 : 8} scope="rowgroup">{group} <span className="mono">{entries.length}</span></th></tr>}
          {entries.map(({ job, index }) => {
          const canCancel = ["queued", "preparing", "downloading", "converting"].includes(job.phase);
          const canRetry = ["failed", "cancelled", "interrupted"].includes(job.phase);
          const percent = job.percent;
          const file = job.phase === "completed" ? job.outputPath : null;
          const inspect = () => useStudio.getState().inspectJob(job);
          const actions = [
            { label: "Открыть Inspector", icon: PanelRight, action: inspect },
            ...(file ? [
              { label: "Слушать", icon: Play, action: () => useStudio.getState().playJob(job) },
              { label: "Открыть файл", icon: ArrowUpRight, action: () => void api.openResult(job.id, false).catch(report) },
              { label: "Показать в Проводнике", icon: FolderOpen, action: () => void api.openResult(job.id, true).catch(report) },
              { label: "Копировать путь", icon: Copy, action: () => copyResultPath(file) },
            ] : []),
            ...(canCancel && !busy.includes(job.id) ? [{ label: "Отменить задачу", icon: X, action: () => void run(job.id, () => api.cancel(job.id)) }] : []),
            ...(canRetry && !busy.includes(job.id) ? [{ label: "Повторить задачу", icon: RotateCcw, action: () => void run(job.id, () => api.retry(job.id)) }] : []),
          ];
          return <ContextMenu.Root key={job.id}>
            <ContextMenu.Trigger asChild><tr data-phase={job.phase} data-selected={selected === job.id || undefined}>
            <td className="row-index mono">{String(index + 1).padStart(2, "0")}</td>
            <td className="job-name"><button type="button" className="job-link" data-inspect-id={job.id} aria-label={`Inspector: ${job.title}`} onClick={inspect} title={job.title}>
              <strong>{job.title}</strong>
            </button><small>{job.artist ? `${job.artist} · ` : ""}{sourceNames[job.source]}</small></td>
            <td className="mono">{resultFormat(job)}</td>
            {history ? <td className="mono">{job.finished ? new Date(job.finished * 1000).toLocaleDateString("ru") : "—"}</td> :
              <td className="progress-cell"><div className="progress-wrap">
                <progress value={percent ?? (job.phase === "queued" || canRetry ? 0 : undefined)} max={100} aria-label={`Прогресс: ${job.title}`} />
                <span className="mono">{percent === null ? "—" : `${Math.round(percent)}%`}</span>
              </div></td>}
            <td className="mono nowrap">{size(job.bytes)}{job.total && job.total !== job.bytes ? ` / ${size(job.total)}` : ""}</td>
            {!history && <td className="mono nowrap">{job.speed ? `${size(job.speed)}/с` : "—"}{job.eta !== null && <small>ETA {timecode(job.eta)}</small>}</td>}
            <td><span className="job-status"><i />{phaseNames[job.phase]}</span></td>
            <td><div className="table-actions">
              {canCancel && <Button className="icon small" title="Отменить" aria-label="Отменить" disabled={busy.includes(job.id)}
                onClick={() => void run(job.id, () => api.cancel(job.id))}><X /></Button>}
              {canRetry && <Button className="icon small" title="Повторить / возобновить" aria-label="Повторить" disabled={busy.includes(job.id)}
                onClick={() => void run(job.id, () => api.retry(job.id))}><RotateCcw /></Button>}
              {file && <>
                <Button className="icon small" title="Открыть файл" aria-label="Открыть файл" onClick={() => void api.openResult(job.id, false).catch(report)}><ArrowUpRight /></Button>
                <Button className="icon small" title="Показать в Проводнике" aria-label="Показать в Проводнике" onClick={() => void api.openResult(job.id, true).catch(report)}><FolderOpen /></Button>
              </>}
              {job.phase === "completed" && !file && <Check size={14} />}
              <Menu label={`Действия: ${job.title}`} icon={<Ellipsis />}>
                {actions.map(({ label, icon: Icon, action }) => <MenuItem key={label} onSelect={action}><Icon size={14} /> {label}</MenuItem>)}
              </Menu>
            </div></td>
          </tr></ContextMenu.Trigger>
          <ContextMenu.Portal><ContextMenu.Content className="menu" collisionPadding={8}>
            {actions.map(({ label, icon: Icon, action }) => <ContextMenu.Item className="menu-item" key={label} onSelect={action}><Icon size={14} /> {label}</ContextMenu.Item>)}
          </ContextMenu.Content></ContextMenu.Portal>
          </ContextMenu.Root>;
        })}</tbody>)}
      </table>
    </div>
  );
}
