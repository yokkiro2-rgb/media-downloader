import { ArrowUpRight, AudioLines, Copy, FileAudio, FolderOpen, GripHorizontal, Play, X } from "lucide-react";
import { useEffect, useRef, useState, type PointerEvent } from "react";
import { toast } from "sonner";
import { api, copyResultPath, playbackUrl, report } from "../api";
import { useStudio } from "../store";
import type { Job, Metadata, ResultDetails } from "../types";
import { Button, Field } from "./controls";
import { phaseNames, size, sourceNames, timecode } from "./jobs";

const textTags = [
  ["title", "Название"], ["artist", "Исполнитель"], ["album", "Альбом"], ["date", "Дата"], ["sourceUrl", "Оригинальный источник"],
] as const;
const writable = new Set(["wav", "flac", "mp3", "m4a", "mp4", "mkv", "webm", "ogg", "opus"]);

export function TagFields({ value, onChange, disabled }: { value: Metadata; onChange: (value: Metadata) => void; disabled?: boolean }) {
  return <>{textTags.map(([key, label]) => <Field label={label} key={key}>
    <input value={value[key]} required={key === "title"} disabled={disabled}
      onChange={event => onChange({ ...value, [key]: event.target.value })} />
  </Field>)}</>;
}

function DragFile({ job }: { job: Job }) {
  const start = useRef<{ x: number; y: number } | null>(null);
  const suppressClick = useRef(false);
  const begin = (event: PointerEvent<HTMLButtonElement>) => {
    if (event.button !== 0 || event.pointerType !== "mouse") return;
    start.current = { x: event.clientX, y: event.clientY };
    suppressClick.current = false;
    event.currentTarget.setPointerCapture(event.pointerId);
  };
  return <Button className="drag-file" onPointerDown={begin} onLostPointerCapture={() => { start.current = null; }}
    onPointerMove={event => {
      if (!start.current || !(event.buttons & 1) || Math.hypot(event.clientX - start.current.x, event.clientY - start.current.y) < 6) return;
      start.current = null;
      suppressClick.current = true;
      event.currentTarget.releasePointerCapture(event.pointerId);
      void api.dragResult(job.id).catch(report);
    }}
    title="Перетащи файл в другую программу. Нажатие открывает Проводник."
    onClick={event => {
      if (!suppressClick.current || event.detail === 0) void api.openResult(job.id, true).catch(report);
      suppressClick.current = false;
    }}><GripHorizontal /> Перетащить файл</Button>;
}

export function Inspector({ job }: { job: Job }) {
  const [details, setDetails] = useState<ResultDetails | null>(null);
  const [cover, setCover] = useState<string | null>(null);
  const [problem, setProblem] = useState("");
  const [draft, setDraft] = useState<Metadata | null>(null);
  const [saving, setSaving] = useState(false);
  const [peaks, setPeaks] = useState<number[] | null>(null);
  const [waveBusy, setWaveBusy] = useState(false);
  const title = useRef<HTMLHeadingElement>(null);
  const file = job.phase === "completed" ? job.outputPath : null;
  const extension = file?.split(".").at(-1)?.toLowerCase() ?? "";
  const media = details?.media;
  const audio = media?.formats.filter(format => format.audioCodec) ?? [];
  useEffect(() => { title.current?.focus({ preventScroll: true }); }, []);
  useEffect(() => {
    if (!file) return;
    let active = true;
    let artwork: string | null = null;
    setProblem("");
    void api.resultDetails(job.id).then(result => {
      if (!active) return;
      setDetails(result);
      if (result.cover?.length) {
        artwork = URL.createObjectURL(new Blob([Uint8Array.from(result.cover)], { type: "image/jpeg" }));
        setCover(artwork);
      }
    }).catch(error => { if (active) setProblem(String(error)); });
    return () => {
      active = false;
      if (artwork) URL.revokeObjectURL(artwork);
    };
  }, [file, job.id]);
  function waveform() {
    setWaveBusy(true);
    void api.waveform(job.id).then(setPeaks).catch(report).finally(() => setWaveBusy(false));
  }
  async function save() {
    if (!draft || saving) return;
    setSaving(true);
    try {
      const state = useStudio.getState();
      if (state.playerJob?.id === job.id) state.playJob(null);
      await api.saveResultTags(job.id, draft);
      setDetails(current => current && ({ ...current, media: { ...current.media, metadata: draft } }));
      setDraft(null);
      toast.success("Теги файла обновлены");
    } catch (error) { report(error); }
    finally { setSaving(false); }
  }
  return <>
    <header className="inspector-header panel-title">
      <h2 tabIndex={-1} ref={title} id="inspector-title"><span className="mono">01 / </span> Inspector</h2>
      <Button className="icon small flat" aria-label="Закрыть Inspector" title="Закрыть Inspector" onClick={() => useStudio.getState().inspectJob(null)}><X /></Button>
    </header>
    <div className="inspector-body">
      <div className="inspector-identity">
        <div className="artwork">{cover ? <img src={cover} alt="Обложка файла" /> : <FileAudio />}</div>
        <div><p className="eyebrow">{sourceNames[job.source]} / {phaseNames[job.phase]}</p>
          <strong className="wrap">{media?.metadata.title || job.title}</strong>
          <p className="subtle wrap">{media?.metadata.artist || job.artist}</p></div>
      </div>
      {file && <>
        <div className="toolbar">
          {(audio.length > 0 || !media) && <Button className="primary small" onClick={() => useStudio.getState().playJob(job)}><Play /> Слушать</Button>}
          <Button className="small" onClick={() => void api.openResult(job.id, false).catch(report)}><ArrowUpRight /> Открыть</Button>
          <Button className="small" onClick={() => void api.openResult(job.id, true).catch(report)}><FolderOpen /> Папка</Button>
          <Button className="icon small" aria-label="Копировать путь" title="Копировать путь" onClick={() => copyResultPath(file)}><Copy /></Button>
          {navigator.userAgent.includes("Windows") && <DragFile job={job} />}
        </div>
        <p className="result-path mono wrap">{file}</p>
      </>}
      {problem && <p className="warning wrap" role="status">{problem}</p>}
      {file && !media && !problem && <p className="subtle" role="status">Чтение файла…</p>}
      {details?.cover_error && <p className="warning wrap">Обложка: {details.cover_error}</p>}
      {media && <>
        <dl className="inspector-facts mono">
          <div><dt>Контейнер</dt><dd>{extension.toUpperCase()}</dd></div>
          <div><dt>Длительность</dt><dd>{timecode(media.duration)}</dd></div>
          <div><dt>Размер</dt><dd>{size(job.bytes ?? media.formats[0]?.size ?? null)}</dd></div>
          {media.formats.map((format, index) => <div key={`${format.id}:${index}`}>
            <dt>{format.audioCodec ? "Аудио" : "Видео"} {format.id}</dt>
            <dd>{format.audioCodec ?? format.videoCodec}
              {format.sampleRate ? ` · ${format.sampleRate / 1000} кГц` : ""}
              {format.audioBitrate ? ` · ${Math.round(format.audioBitrate)} кбит/с` : ""}
              {format.width && format.height ? ` · ${format.width}×${format.height}` : ""}</dd>
          </div>)}
        </dl>
        {audio.length > 0 && <section className="inspector-section">
          <div className="panel-title"><h3>Звуковая волна</h3>
            {!peaks && <Button className="small" disabled={waveBusy} onClick={waveform}><AudioLines /> {waveBusy ? "Анализ…" : "Построить"}</Button>}
          </div>
          {peaks && <svg viewBox="0 0 480 80" preserveAspectRatio="none" role="img" aria-label="Амплитуда первого аудиопотока">
            <path className="wave-axis" d="M0 40H480" />
            <path className="wave-peaks" d={peaks.map((peak, index) => {
              const x = ((index + 0.5) * 480 / peaks.length).toFixed(2);
              const y = Math.max(0.5, peak * 38);
              return `M${x} ${(40 - y).toFixed(2)}V${(40 + y).toFixed(2)}`;
            }).join(" ")} />
          </svg>}
        </section>}
        <section className="inspector-section">
          <div className="panel-title"><h3>Метаданные файла</h3>
            {!draft && writable.has(extension) && <Button className="small" onClick={() => setDraft(media.metadata)}>Редактировать</Button>}
          </div>
          {draft
            ? <form className="panel-body metadata-form" onSubmit={event => { event.preventDefault(); void save(); }}>
                <TagFields value={draft} onChange={setDraft} disabled={saving} />
                <div className="modal-actions"><Button disabled={saving} onClick={() => setDraft(null)}>Отмена</Button>
                  <Button className="primary" type="submit" disabled={saving}>Записать в файл</Button></div>
              </form>
            : <dl className="inspector-facts">{textTags.map(([key, label]) => <div key={key}>
                <dt>{label}</dt><dd className="wrap">{media.metadata[key] || "—"}</dd>
              </div>)}</dl>}
        </section>
      </>}
      {job.message && <p className="warning wrap">{job.message}</p>}
      {job.warnings.length > 0 && <ul className="warning-list wrap">{job.warnings.map((warning, index) => <li key={index}>{warning}</li>)}</ul>}
      {["queued", "preparing", "downloading", "converting"].includes(job.phase) &&
        <Button onClick={() => void api.cancel(job.id).catch(report)}>Отменить задачу</Button>}
      {["failed", "cancelled", "interrupted"].includes(job.phase) &&
        <Button onClick={() => void api.retry(job.id).catch(report)}>Повторить задачу</Button>}
    </div>
  </>;
}

export function Player({ job }: { job: Job }) {
  const [failed, setFailed] = useState(false);
  return <section className="player" aria-label="Аудиоплеер">
    <AudioLines size={17} />
    <div className="player-title"><span className="eyebrow">ПРОСЛУШИВАНИЕ</span><strong className="truncate" title={job.title}>{job.title}</strong></div>
    {failed ? <span className="subtle" role="status">Файл недоступен или формат не поддерживается плеером.</span>
      : <audio src={playbackUrl(job.id)} controls autoPlay preload="metadata" onError={() => setFailed(true)} aria-label={`Воспроизведение: ${job.title}`} />}
    {failed && <Button className="small" onClick={() => void api.openResult(job.id, false).catch(report)}>Открыть файл</Button>}
    <Button className="icon small flat" title="Закрыть плеер" aria-label="Закрыть плеер" onClick={() => useStudio.getState().playJob(null)}><X /></Button>
  </section>;
}
