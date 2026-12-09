import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { readText } from "@tauri-apps/plugin-clipboard-manager";
import { open } from "@tauri-apps/plugin-dialog";
import { Clipboard, Download, FileAudio, FilePlus2, ListFilter, Loader2, Pencil, Search, X } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import { api, report } from "../api";
import { useAppearance } from "../appearance";
import { useStudio } from "../store";
import type { Input, Inspection, Job, Media, Metadata, Output, Settings } from "../types";
import { Button, Modal, Panel, Select } from "./controls";
import { TagFields } from "./inspector";
import { JobTable, size, sourceNames, timecode } from "./jobs";
import { changeMode, defaultOutput, DestinationControls, FormatControls } from "./output";

const linkPattern = /^(https?:\/\/)?((www\.|m\.|music\.)?youtube\.com|youtu\.be|(www\.|m\.|on\.)?soundcloud\.com|soundcloud\.app\.goo\.gl)\//i;
const identity = (media: Media) => `${media.input.kind}:${media.input.value}`;

export function Downloader({ settings, jobs }: { settings: Settings; jobs: Job[] }) {
  const presets = useStudio(state => state.presets);
  const layout = useAppearance(state => state.layout);
  const [output, setOutput] = useState(() => defaultOutput(settings.destination, settings.filename));
  const [presetId, setPresetId] = useState("original");
  const [text, setText] = useState("");
  const [inspection, setInspection] = useState<Inspection | null>(null);
  const [selection, setSelection] = useState<Set<string>>(new Set());
  const [active, setActive] = useState<string | null>(null);
  const [edits, setEdits] = useState<Record<string, Metadata>>({});
  const [editing, setEditing] = useState<Media | null>(null);
  const [formats, setFormats] = useState<Media | null>(null);
  const [loading, setLoading] = useState(false);
  const [adding, setAdding] = useState(false);
  const [suggestion, setSuggestion] = useState("");
  const [dragging, setDragging] = useState(false);
  const inputRef = useRef<HTMLInputElement>(null);
  const reading = useRef(false);
  const sourceEditId = useRef(0);
  const clipboardLast = useRef("");
  const previousDefaults = useRef({ destination: settings.destination, filename: settings.filename });

  const selected = inspection?.items.filter(media => selection.has(identity(media))) ?? [];
  const focused = inspection?.items.find(media => identity(media) === active) ?? inspection?.items[0];
  const audioOnly = selected.some(media => media.source === "soundCloud" || media.source === "local" && !media.formats.some(format => format.videoCodec));

  useEffect(() => {
    const previous = previousDefaults.current;
    previousDefaults.current = { destination: settings.destination, filename: settings.filename };
    setOutput(output => ({
      ...output,
      destination: output.destination === previous.destination ? settings.destination : output.destination,
      filename: output.filename === previous.filename ? settings.filename : output.filename,
    }));
  }, [settings.destination, settings.filename]);

  const showResults = useCallback((result: Inspection) => {
    setInspection(result);
    setSelection(new Set(result.items.map(identity)));
    setActive(result.items[0] ? identity(result.items[0]) : null);
    setEdits({});
    if (result.items.some(media => media.source === "soundCloud" || media.source === "local" && !media.formats.some(format => format.videoCodec))) {
      setOutput(previous => changeMode(previous, "audio"));
    }
    if (result.unavailable) toast.info(`Недоступных элементов: ${result.unavailable}`);
  }, []);

  const analyze = useCallback(async (inputs: Input[]) => {
    if (reading.current || !inputs.length) return;
    reading.current = true;
    const requestId = ++sourceEditId.current;
    setInspection(null);
    setSelection(new Set());
    setLoading(true);
    try {
      if (inputs.length === 1) {
        const result = await api.inspect(inputs[0]);
        if (requestId === sourceEditId.current) showResults(result);
      } else {
        const combined: Inspection = { title: "Импорт", playlist: true, items: [], unavailable: 0 };
        for (const input of inputs) {
          if (requestId !== sourceEditId.current) return;
          try {
            const result = await api.inspect(input);
            combined.items.push(...result.items);
            combined.unavailable += result.unavailable;
          } catch (error) {
            combined.unavailable += 1;
            report(error);
          }
        }
        combined.items = [...new Map(combined.items.map(item => [identity(item), item])).values()];
        if (requestId === sourceEditId.current && combined.items.length) showResults(combined);
      }
    } catch (error) {
      if (requestId === sourceEditId.current) report(error);
    } finally { reading.current = false; setLoading(false); }
  }, [showResults]);

  const importPaths = useCallback(async (paths: string[]) => {
    try {
      const { inputs, skipped } = await api.importPaths(paths);
      if (skipped) toast.info(`Пропущено строк или файлов: ${skipped}`);
      if (!inputs.length) { toast.info("Подходящие ссылки или медиафайлы не найдены."); return; }
      setText(inputs.length === 1 ? inputs[0].value : "");
      await analyze(inputs);
    } catch (error) { report(error); }
  }, [analyze]);

  const importText = useCallback((value: string) => {
    const lines = [...new Set(value.split(/\r?\n/).map(line => line.trim()).filter(line => linkPattern.test(line)))];
    if (lines.length === 0) {
      toast.info("В тексте не найдены ссылки YouTube или SoundCloud.");
      return;
    }
    setText(lines.length === 1 ? lines[0] : "");
    setSuggestion("");
    void analyze(lines.map(value => ({ kind: "remote", value })));
  }, [analyze]);

  useEffect(() => {
    let disposed = false;
    const listener = getCurrentWebviewWindow().listen<string[]>("media-file-drop", event => {
      if (event.payload.length) void importPaths(event.payload);
      else toast.error("WebView2 не передал путь. Выбери файл через кнопку «Открыть файлы».");
    });
    void listener.then(unlisten => { if (disposed) unlisten(); }).catch(report);
    return () => { disposed = true; void listener.then(unlisten => unlisten()).catch(() => undefined); };
  }, [importPaths]);

  useEffect(() => {
    if (!settings.clipboard) return;
    let disposed = false;
    const timer = window.setInterval(() => {
      if (document.visibilityState !== "visible") return;
      void readText().then(value => {
        const next = value.trim();
        if (!disposed && next !== clipboardLast.current) {
          clipboardLast.current = next;
          if (linkPattern.test(next) && !/\s/.test(next)) setSuggestion(next);
        }
      }).catch(() => undefined);
    }, 1400);
    return () => { disposed = true; window.clearInterval(timer); };
  }, [settings.clipboard]);

  useEffect(() => {
    const target = () => inputRef.current?.focus();
    window.addEventListener("media-focus-link", target);
    return () => window.removeEventListener("media-focus-link", target);
  }, []);

  function changeText(value: string) {
    ++sourceEditId.current;
    setText(value);
    setInspection(null);
    setEdits({});
  }

  function chooseItem(media: Media, checked: boolean) {
    const key = identity(media);
    setSelection(previous => {
      const next = new Set(previous);
      if (checked) next.add(key); else next.delete(key);
      return next;
    });
    if (checked && media.source === "soundCloud") setOutput(current => changeMode(current, "audio"));
  }

  async function enrich(media: Media, show: (media: Media) => void) {
    if (media.formats.length > 0) { show(media); return; }
    try {
      const response = await api.inspect(media.input);
      const detailed = response.items[0];
      if (!detailed || response.playlist) throw new Error("Ссылка не ведёт на отдельный медиафайл.");
      const key = identity(media);
      const item = { ...detailed, input: media.input };
      setInspection(previous => previous ? { ...previous, items: previous.items.map(current => identity(current) === key ? item : current) } : null);
      show(item);
    } catch (error) { report(error); }
  }

  async function enqueue() {
    if (!selected.length || adding) return;
    setAdding(true);
    try {
      const chosen = audioOnly ? changeMode(output, "audio") : output;
      const result = await api.enqueue(selected.map(media => ({
        media, output: chosen, editedMetadata: edits[identity(media)] ?? null,
      })));
      useStudio.getState().mergeQueue(result);
      toast.success(`Добавлено в очередь: ${selected.length}`);
    } catch (error) { report(error); }
    finally { setAdding(false); }
  }

  const displayed = focused ? edits[identity(focused)] ?? focused.metadata : null;
  const sample = focused?.formats.findLast(format => format.audioCodec && format.sampleRate);
  const previewImage = displayed?.artwork && /^https:\/\/([^/]+\.)?(ytimg\.com|sndcdn\.com)\//i.test(displayed.artwork) ? displayed.artwork : null;
  const matchesClipboard = settings.clipboard && suggestion && suggestion !== text;
  const currentOutput = audioOnly ? changeMode(output, "audio") : output;
  const applyOutput = (value: Output) => { setOutput(value); setPresetId(""); };

  return <div className={`downloader-view ${dragging ? "drag-active" : ""}`}
    onDragLeave={event => { if (!(event.relatedTarget instanceof Node) || !event.currentTarget.contains(event.relatedTarget)) setDragging(false); }}
    onDragOver={event => {
      if (["Files", "text/uri-list", "text/plain"].some(type => event.dataTransfer.types.includes(type))) {
        event.preventDefault();
        setDragging(true);
      }
    }}
    onDrop={event => {
      event.preventDefault();
      setDragging(false);
      if (event.dataTransfer.files.length) {
        const platform = (window as Window & { chrome?: { webview?: {
          postMessageWithAdditionalObjects?: (message: string, files: File[]) => void;
        } } }).chrome?.webview;
        if (platform?.postMessageWithAdditionalObjects) {
          try { platform.postMessageWithAdditionalObjects("media-downloader.drop.files", Array.from(event.dataTransfer.files)); }
          catch (error) { report(error); }
        } else { toast.error("Для перетаскивания файлов нужен актуальный WebView2. Можно выбрать файл через «Открыть файлы»."); }
        return;
      }
      const value = event.dataTransfer.getData("text/uri-list") || event.dataTransfer.getData("text/plain");
      if (value) importText(value);
    }}>
    <form className="link-row" onSubmit={event => { event.preventDefault(); importText(text); }}>
      <div className="link-input">
        <Search />
        <input ref={inputRef} aria-label="Ссылка на медиа" autoFocus spellCheck={false} value={text}
          placeholder="Вставь ссылку YouTube или SoundCloud" onChange={event => changeText(event.target.value)} />
        {text && <Button className="icon flat" aria-label="Очистить" title="Очистить" onClick={() => { changeText(""); inputRef.current?.focus(); }}><X /></Button>}
      </div>
      <Button onClick={() => void readText().then(importText).catch(report)} title="Вставить ссылку"><Clipboard /> Вставить</Button>
      <Button type="submit" className="selected" disabled={loading || !text.trim()}>
        {loading ? <Loader2 className="spinner" /> : <Search />} Найти
      </Button>
      <Button className="icon" title="Открыть файлы или список ссылок" aria-label="Открыть файлы"
        onClick={() => void open({ multiple: true, title: "Файл или список ссылок" })
          .then(paths => { if (paths) void importPaths(Array.isArray(paths) ? paths : [paths]); }).catch(report)}><FilePlus2 /></Button>
    </form>
    {matchesClipboard && <div className="clipboard-hint">
      <Clipboard /><span title={suggestion}>В буфере обмена есть ссылка.</span>
      <Button className="small" onClick={() => importText(suggestion)}>Загрузить данные</Button>
      <Button className="icon small flat" aria-label="Скрыть подсказку" onClick={() => setSuggestion("")}><X /></Button>
    </div>}
    {layout.preview && (!layout.focus || focused) && <section className="media-strip" aria-label="Данные источника">
      <div className="artwork">{previewImage ? <img src={previewImage} alt={`Обложка: ${displayed?.title}`} referrerPolicy="no-referrer" /> : <FileAudio />}</div>
      {displayed && focused ? <>
        <div className="media-cell track"><span>Название</span><strong title={displayed.title}>{displayed.title}</strong>
          <small title={displayed.artist}>{displayed.artist || "Исполнитель не указан"}</small></div>
        <div className="media-cell"><span>Длительность</span><strong className="mono">{timecode(focused.duration)}</strong></div>
        <div className="media-cell"><span>Источник</span><strong>{sourceNames[focused.source]}</strong>
          {sample?.sampleRate && <small className="mono">{sample.sampleRate / 1000} кГц · {sample.audioCodec}</small>}</div>
        <div className="preview-actions">
          <Button className="small" onClick={() => void enrich(focused, setEditing)}><Pencil /> Теги</Button>
          <Button className="small" onClick={() => void enrich(focused, setFormats)}><ListFilter /> Потоки</Button>
        </div>
      </> : <div className="media-empty"><strong>{loading ? "Получение данных…" : "Нет выбранного медиа"}</strong>
        <span>Вставь ссылку или перетащи медиа, .txt либо .url.</span></div>}
    </section>}
    {inspection?.playlist && <Panel title={inspection.title || "Плейлист"} className="playlist"
      action={<div className="toolbar"><span className="mono">{selected.length} / {inspection.items.length}</span>
        <Button className="small" onClick={() => setSelection(new Set(inspection.items.map(identity)))}>Выбрать всё</Button>
        <Button className="small" onClick={() => setSelection(new Set())}>Снять</Button></div>}>
      <div className="playlist-list">
        {inspection.items.map((media, index) => <div className="playlist-row" key={`${identity(media)}:${index}`} data-current={active === identity(media)}>
          <input type="checkbox" aria-label={`Выбрать ${media.metadata.title}`} checked={selection.has(identity(media))}
            onChange={event => chooseItem(media, event.target.checked)} />
          <button type="button" className="playlist-title" onClick={() => setActive(identity(media))}>
            <span className="mono">{index + 1}</span> {edits[identity(media)]?.title ?? media.metadata.title}
          </button>
          <span className="mono">{timecode(media.duration)}</span>
        </div>)}
      </div>
    </Panel>}
    <div className="download-options">
      <Panel title="Формат" action={<Select aria-label="Пресет" value={presetId} onChange={event => {
        const preset = presets.find(item => item.id === event.target.value);
        if (preset) { setPresetId(preset.id); setOutput(audioOnly ? changeMode(preset.output, "audio") : { ...preset.output }); }
      }}><option value="">Свои параметры</option>{presets.map(preset => <option key={preset.id} value={preset.id}>{preset.name}</option>)}</Select>}>
        <div className="panel-body"><FormatControls output={currentOutput} onChange={applyOutput} audioOnly={audioOnly} expanded={!layout.focus && layout.mode === "advanced"} /></div>
      </Panel>
      <Panel title="Сохранение">
        <div className="panel-body"><DestinationControls output={currentOutput} onChange={applyOutput} /></div>
      </Panel>
      <aside className="download-action">
        <Button className="primary" disabled={!selected.length || adding || loading} onClick={() => void enqueue()}>
          {adding ? <Loader2 className="spinner" /> : <Download />} {selected.length > 1 ? `В очередь (${selected.length})` : "Скачать"}
        </Button>
        <small>Занятые имена получают суффикс.</small>
      </aside>
    </div>
    {layout.queue && !layout.focus && <Panel title="Очередь загрузок" className="queue-compact"
      action={<Button className="small flat" onClick={() => useStudio.getState().navigate("queue")}>Открыть очередь</Button>}>
      <JobTable jobs={jobs.slice(-8)} compact />
    </Panel>}
    {editing && <MetadataEditor metadata={edits[identity(editing)] ?? editing.metadata} close={() => setEditing(null)}
      save={tags => { setEdits(previous => ({ ...previous, [identity(editing)]: tags })); setEditing(null); }} />}
    {formats && <Modal title="Доступные потоки" subtitle={formats.metadata.title} close={() => setFormats(null)}>
      <div className="table-scroll"><table className="job-table formats-table">
        <thead><tr><th>ID</th><th>Контейнер</th><th>Разрешение</th><th>Видео</th><th>Аудио</th><th>Размер</th></tr></thead>
        <tbody>{formats.formats.map((format, index) => <tr key={`${format.id}:${index}`}>
          <td className="mono">{format.id}</td><td>{format.extension}</td><td className="mono">{format.width && format.height ? `${format.width}×${format.height}` : "—"}</td>
          <td>{format.videoCodec ?? "—"}</td><td>{format.audioCodec ?? "—"} {format.audioBitrate ? `${Math.round(format.audioBitrate)}k` : ""}</td>
          <td className="mono">{size(format.size)}</td></tr>)}</tbody>
      </table></div>
    </Modal>}
  </div>;
}

function MetadataEditor({ metadata, close, save }: { metadata: Metadata; close: () => void; save: (metadata: Metadata) => void }) {
  const [draft, setDraft] = useState(metadata);
  const set = (key: keyof Metadata, value: string) => setDraft(previous => ({ ...previous, [key]: value }));
  return <Modal title="Метаданные" subtitle="Изменения применяются к имени и тегам этой композиции." close={close}>
    <form className="metadata-form" onSubmit={event => { event.preventDefault(); save(draft); }}>
      <TagFields value={draft} onChange={setDraft} />
      <div className="toolbar">
        <Button onClick={() => void open({ title: "Выбрать обложку", filters: [{ name: "Изображения", extensions: ["jpg", "jpeg", "png", "webp"] }] })
          .then(path => { if (typeof path === "string") set("artwork", path); }).catch(report)}>Заменить обложку</Button>
        <span className="subtle truncate" title={draft.artwork}>{draft.artwork === metadata.artwork ? "Из источника" : draft.artwork.split(/[\\/]/).at(-1)}</span>
      </div>
      <div className="modal-actions"><Button onClick={close}>Отмена</Button><Button className="primary" type="submit">Применить</Button></div>
    </form>
  </Modal>;
}
