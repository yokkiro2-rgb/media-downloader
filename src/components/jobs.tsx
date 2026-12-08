import { AlertCircle, ArrowUpRight, Check, Clock3, FolderOpen, ListMusic, RotateCcw, X } from "lucide-react";
import { useState } from "react";
import { api, report } from "../api";
import type { Job, Phase, Source } from "../types";
import { Button, Modal } from "./controls";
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

export function JobTable({ jobs, history = false, compact = false }: { jobs: Job[]; history?: boolean; compact?: boolean }) {
  const [detail, setDetail] = useState<Job | null>(null);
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
  return <>
    <div className={`table-scroll ${compact ? "compact" : ""}`}>
      <table className="job-table">
        <thead><tr>
          <th className="row-index">#</th><th>Название / источник</th><th>Формат</th>
          {history ? <th>Сохранено</th> : <th>Прогресс</th>}
          <th>Размер</th>
          {!history && <th>Скорость / ETA</th>}
          <th>Состояние</th><th className="row-actions">Действия</th>
        </tr></thead>
        <tbody>{jobs.map((job, index) => {
          const canCancel = ["queued", "preparing", "downloading", "converting"].includes(job.phase);
          const canRetry = ["failed", "cancelled", "interrupted"].includes(job.phase);
          const percent = job.percent;
          const format = job.outputPath?.split(".").at(-1)?.toUpperCase() ?? formatNames[job.format];
          return <tr key={job.id} data-phase={job.phase}>
            <td className="row-index mono">{String(index + 1).padStart(2, "0")}</td>
            <td className="job-name"><strong title={job.title}>{job.title}</strong><small>{job.artist ? `${job.artist} · ` : ""}{sourceNames[job.source]}</small></td>
            <td className="mono">{format}</td>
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
              {job.outputPath && <>
                <Button className="icon small" title="Открыть файл" aria-label="Открыть файл" onClick={() => void api.openResult(job.id, false).catch(report)}><ArrowUpRight /></Button>
                <Button className="icon small" title="Показать в Проводнике" aria-label="Показать в Проводнике" onClick={() => void api.openResult(job.id, true).catch(report)}><FolderOpen /></Button>
              </>}
              {(job.message || job.warnings.length > 0) && <Button className="icon small" title="Подробности" aria-label="Подробности"
                onClick={() => setDetail(job)}><AlertCircle /></Button>}
              {job.phase === "completed" && !job.outputPath && <Check size={14} />}
            </div></td>
          </tr>;
        })}</tbody>
      </table>
    </div>
    {detail && <Modal title={phaseNames[detail.phase]} subtitle={detail.title} close={() => setDetail(null)}>
      {detail.outputPath && <p className="mono wrap">{detail.outputPath}</p>}
      {detail.message && <p className="wrap">{detail.message}</p>}
      {detail.warnings.length > 0 && <ul className="warning-list">{detail.warnings.map(warning => <li key={warning}>{warning}</li>)}</ul>}
      <Button onClick={() => void api.logsWindow().catch(report)}>Технический журнал</Button>
    </Modal>}
  </>;
}
