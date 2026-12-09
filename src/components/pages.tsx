import { AlertCircle, Check, Download, History, RefreshCw, Search, Terminal, Trash2 } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { toast } from "sonner";
import { api, report } from "../api";
import { applyTheme, useAppearance, useTheme } from "../appearance";
import { useStudio } from "../store";
import type { Job, Preset, Settings, Source } from "../types";
import { Button, Disclosure, Field, FolderField, Modal, Panel, Select, Toggle } from "./controls";
import { JobTable, resultFormat, sourceNames } from "./jobs";
import { defaultOutput, DestinationControls, formatNames, FormatControls, Naming } from "./output";
import { ThemeStudio } from "./theme-studio";
import { ShortcutSettings, WorkspaceSettings } from "./workspace";

export function QueuePage({ jobs }: { jobs: Job[] }) {
  const [filter, setFilter] = useState("all");
  const items = jobs.filter(job => filter === "all" || (filter === "active"
    ? ["queued", "preparing", "downloading", "converting", "saving"].includes(job.phase)
    : filter === "error" ? ["failed", "cancelled", "interrupted"].includes(job.phase) : job.phase === "completed"));
  return <Panel title="Очередь загрузок" action={<div className="toolbar">
    <Select aria-label="Фильтр очереди" value={filter} onChange={event => setFilter(event.target.value)}>
      <option value="all">Все задачи</option><option value="active">В работе</option>
      <option value="error">Требуют внимания</option><option value="done">Завершённые</option>
    </Select><span className="mono">{items.length}</span></div>}>
    <JobTable jobs={items} />
  </Panel>;
}

export function HistoryPage() {
  const [query, setQuery] = useState("");
  const [source, setSource] = useState<Source | null>(null);
  const [format, setFormat] = useState("");
  const [from, setFrom] = useState("");
  const [until, setUntil] = useState("");
  const [sort, setSort] = useState("recent");
  const [group, setGroup] = useState("none");
  const [items, setItems] = useState<Job[]>([]);
  const [loading, setLoading] = useState(true);
  const revision = useStudio(state => state.historyRevision);
  useEffect(() => {
    let active = true;
    setLoading(true);
    const timer = window.setTimeout(() => {
      void api.history(query, source).then(history => { if (active) setItems(history); })
        .catch(error => { if (active) report(error); }).finally(() => { if (active) setLoading(false); });
    }, 140);
    return () => { active = false; window.clearTimeout(timer); };
  }, [query, source, revision]);
  const formats = useMemo(() => [...new Set(items.map(resultFormat))].sort(), [items]);
  const visible = useMemo(() => {
    const min = from ? new Date(`${from}T00:00:00`).getTime() : -Infinity;
    const end = until ? new Date(`${until}T00:00:00`) : null;
    const max = end ? end.setDate(end.getDate() + 1) : Infinity;
    const filtered = items.filter(job => {
      const saved = (job.finished ?? 0) * 1000;
      return (!format || resultFormat(job) === format) && saved >= min && saved < max;
    });
    if (sort === "name") filtered.sort((a, b) => a.title.localeCompare(b.title, "ru"));
    if (sort === "size") filtered.sort((a, b) => (b.bytes ?? 0) - (a.bytes ?? 0));
    if (sort === "old") filtered.reverse();
    return filtered;
  }, [items, format, from, until, sort]);
  const groupBy = group === "source" ? (job: Job) => sourceNames[job.source]
    : group === "format" ? resultFormat
      : group === "date" ? (job: Job) => job.finished ? new Date(job.finished * 1000).toLocaleDateString("ru") : "Без даты"
        : undefined;
  const advanced = useAppearance(state => state.layout.mode === "advanced");
  return <div className="page-flow">
    <div className="page-tools">
      <div className="link-input"><Search /><input aria-label="Поиск по истории" placeholder="Название, исполнитель или путь" value={query} onChange={event => setQuery(event.target.value)} /></div>
      <Select aria-label="Источник" value={source ?? ""} onChange={event => setSource((event.target.value || null) as Source | null)}>
        <option value="">Все источники</option>{Object.entries(sourceNames).map(([id, label]) => <option key={id} value={id}>{label}</option>)}
      </Select>
    </div>
    <Disclosure key={String(advanced)} label="Фильтры и группировка" defaultOpen={advanced}>
      <div className="control-grid history-filters">
        <Field label="Формат"><Select aria-label="Формат истории" value={format} onChange={event => setFormat(event.target.value)}>
          <option value="">Любой формат</option>{[...new Set([...formats, ...(format ? [format] : [])])].map(value => <option value={value} key={value}>{value}</option>)}
        </Select></Field>
        <Field label="С даты"><input type="date" value={from} max={until || undefined} onChange={event => setFrom(event.target.value)} /></Field>
        <Field label="По дату"><input type="date" value={until} min={from || undefined} onChange={event => setUntil(event.target.value)} /></Field>
        <Field label="Порядок"><Select aria-label="Порядок истории" value={sort} onChange={event => setSort(event.target.value)}>
          <option value="recent">Сначала новые</option><option value="old">Сначала старые</option>
          <option value="name">По названию</option><option value="size">По размеру</option>
        </Select></Field>
        <Field label="Группировка"><Select aria-label="Группировка истории" value={group} onChange={event => setGroup(event.target.value)}>
          <option value="none">Без групп</option><option value="date">По дате</option>
          <option value="source">По источнику</option><option value="format">По формату</option>
        </Select></Field>
        <Button onClick={() => { setQuery(""); setSource(null); setFormat(""); setFrom(""); setUntil(""); setSort("recent"); setGroup("none"); }}>Очистить фильтры</Button>
      </div>
    </Disclosure>
    <Panel title="История" action={<span className="mono subtle">{loading ? "Поиск…" : `Файлов: ${visible.length}`}</span>}>
      <JobTable jobs={visible} history groupBy={groupBy} />
    </Panel>
  </div>;
}

export function PresetsPage({ settings }: { settings: Settings }) {
  const presets = useStudio(state => state.presets);
  const [edit, setEdit] = useState<Preset | null>(null);
  const [remove, setRemove] = useState<Preset | null>(null);
  const [busy, setBusy] = useState(false);

  async function save(preset: Preset) {
    setBusy(true);
    try { useStudio.getState().setPresets(await api.savePreset(preset)); setEdit(null); toast.success("Пресет сохранён"); }
    catch (error) { report(error); }
    finally { setBusy(false); }
  }

  async function deletePreset(id: string) {
    setBusy(true);
    try { useStudio.getState().setPresets(await api.deletePreset(id)); setRemove(null); toast.success("Пресет удалён"); }
    catch (error) { report(error); }
    finally { setBusy(false); }
  }

  return <>
    <Panel title="Пресеты" action={<Button className="selected" onClick={() => setEdit({
      id: "", name: "", description: "", builtin: false, output: defaultOutput(settings.destination, settings.filename),
    })}>Новый пресет</Button>}>
      <div className="preset-list">
        {presets.map(preset => <div className="preset-row" key={preset.id}>
          <div className="preset-chip mono">{formatNames[preset.output.format]}</div>
          <div className="preset-name"><strong>{preset.name}</strong><p>{preset.description || preset.output.destination}</p></div>
          <span className="preset-kind">{preset.builtin ? "Встроенный" : "Пользовательский"}</span>
          <div className="toolbar">
            <Button className="small" onClick={() => setEdit(preset.builtin
              ? { ...preset, id: "", name: `${preset.name} · копия`, builtin: false } : preset)}>
              {preset.builtin ? "Создать копию" : "Редактировать"}</Button>
            {!preset.builtin && <Button className="icon small" title="Удалить пресет" aria-label="Удалить пресет" onClick={() => setRemove(preset)}><Trash2 /></Button>}
          </div>
        </div>)}
      </div>
    </Panel>
    {edit && <Modal title={edit.id ? "Редактирование пресета" : "Новый пресет"} subtitle="Сохраняет параметры вывода, путь и шаблон имени." close={() => !busy && setEdit(null)}>
      <form className="metadata-form" onSubmit={event => { event.preventDefault(); void save(edit); }}>
        <Field label="Название"><input value={edit.name} maxLength={64} required onChange={event => setEdit({ ...edit, name: event.target.value })} /></Field>
        <Field label="Описание"><input value={edit.description} onChange={event => setEdit({ ...edit, description: event.target.value })} /></Field>
        <FormatControls output={edit.output} onChange={output => setEdit({ ...edit, output })} />
        <DestinationControls output={edit.output} onChange={output => setEdit({ ...edit, output })} />
        <div className="modal-actions"><Button disabled={busy} onClick={() => setEdit(null)}>Отмена</Button>
          <Button type="submit" className="primary" disabled={busy}>Сохранить</Button></div>
      </form>
    </Modal>}
    {remove && <Modal title="Удаление пресета" subtitle={`Удалить «${remove.name}»? Уже созданные задачи не изменятся.`} close={() => !busy && setRemove(null)}>
      <div className="modal-actions"><Button disabled={busy} onClick={() => setRemove(null)}>Отмена</Button>
        <Button className="primary" disabled={busy} onClick={() => void deletePreset(remove.id)}>Удалить</Button></div>
    </Modal>}
  </>;
}

export function SettingsPage({ settings }: { settings: Settings }) {
  const [draft, setDraft] = useState(settings);
  const [saving, setSaving] = useState(false);
  const [engineBusy, setEngineBusy] = useState(false);
  const engine = useStudio(state => state.engine);
  const dataPath = useStudio(state => state.dataPath);
  const change = (patch: Partial<Settings>) => setDraft(value => ({ ...value, ...patch }));

  async function save() {
    setSaving(true);
    try {
      useStudio.getState().setSettings(draft, await api.saveSettings(draft));
      if (draft.theme !== settings.theme) useAppearance.getState().setTheme("legacy");
      toast.success("Настройки сохранены");
    }
    catch (error) { report(error); }
    finally { setSaving(false); }
  }

  async function engineAction(action: "check" | "update" | "rollback") {
    setEngineBusy(true);
    try {
      let latest = engine?.latest ?? null;
      if (action === "check") latest = await api.engineCheck();
      if (action === "update") { latest = await api.engineUpdate(); toast.success(`yt-dlp ${latest} активирован`); }
      if (action === "rollback") { await api.engineRollback(); toast.success("Предыдущий движок восстановлен"); }
      const current = await api.engine();
      useStudio.getState().setEngine({ ...current, latest });
      if (action === "check" && latest === current.current) toast.success("Установлен актуальный yt-dlp");
    } catch (error) { report(error); }
    finally { setEngineBusy(false); }
  }

  return <div className="page-flow">
    <Panel title="Основные настройки" action={<Button className="selected" disabled={saving} onClick={() => void save()}><Check /> Применить</Button>}>
      <div className="panel-body settings-grid">
        <div className="settings-group">
          <Field label="Классическая тема"><Select aria-label="Классическая тема" value={draft.theme} onChange={event => change({ theme: event.target.value as Settings["theme"] })}>
            <option value="system">System</option><option value="light">Light</option><option value="dark">Dark</option>
          </Select></Field>
          <Field label="Параллельных задач"><Select value={draft.parallel} onChange={event => change({ parallel: Number(event.target.value) })}>
            {[1, 2, 3, 4].map(number => <option key={number} value={number}>{number}</option>)}
          </Select></Field>
          <Toggle title="Следить за буфером обмена" checked={draft.clipboard} onChange={clipboard => change({ clipboard })} />
          <Toggle title="Уведомления Windows" checked={draft.notifications} onChange={notifications => change({ notifications })} />
          <Toggle title="Скрывать в трей при закрытии" checked={draft.tray} onChange={tray => change({ tray })} />
          <Toggle title="Проверять обновления yt-dlp при запуске" checked={draft.automaticUpdates} onChange={automaticUpdates => change({ automaticUpdates })} />
        </div>
        <div className="settings-group">
          <p className="field-label">Папка по умолчанию</p><FolderField value={draft.destination} onChange={destination => change({ destination })} />
          <Naming value={draft.filename} onChange={filename => change({ filename })} />
          <p className="field-label">Данные приложения</p><p className="mono subdued-path">{dataPath}</p>
        </div>
      </div>
    </Panel>
    <ThemeStudio base={settings.theme} />
    <WorkspaceSettings />
    <ShortcutSettings />
    <Panel title="Движок и диагностика" action={<Button className="small" onClick={() => void api.logsWindow().catch(report)}><Terminal /> Журнал</Button>}>
      <div className="panel-body settings-group">
        <div className="engine-details">
          <span>yt-dlp <strong className="mono">{engine?.current || "—"}</strong></span>
          <span>Последняя версия <strong className="mono">{engine?.latest || "—"}</strong></span>
          {engine?.detail && <span className="warning"><AlertCircle /> {engine.detail}</span>}
        </div>
        <div className="toolbar">
          <Button disabled={engineBusy} onClick={() => void engineAction("check")}><RefreshCw /> Проверить</Button>
          <Button disabled={engineBusy} onClick={() => void engineAction("update")}><Download /> Обновить движок</Button>
          <Button disabled={engineBusy || !engine?.rollback} onClick={() => void engineAction("rollback")}>Восстановить версию</Button>
        </div>
      </div>
    </Panel>
  </div>;
}

export function LogsWindow() {
  const [lines, setLines] = useState<string[]>([]);
  const [search, setSearch] = useState("");
  const [base, setBase] = useState<Settings["theme"]>("system");
  const theme = useTheme();
  useEffect(() => applyTheme(base, theme), [base, theme]);
  useEffect(() => {
    let current = true;
    void api.subscribe(event => {
      if (current && event.event === "log") setLines(lines => [...lines.slice(-499), event.data]);
    }).then(snapshot => {
      if (current) setBase(snapshot.settings.theme);
      return api.logs();
    }).then(logs => { if (current) setLines(logs); }).catch(report);
    return () => { current = false; };
  }, []);
  const matches = lines.filter(line => line.toLowerCase().includes(search.toLowerCase()));
  return <div className="logs-window">
    <div className="page-tools"><Terminal /><input aria-label="Фильтр журнала" placeholder="Фильтр журнала" value={search} onChange={event => setSearch(event.target.value)} />
      <Button onClick={() => void api.logs().then(setLines).catch(report)}><RefreshCw /> Обновить</Button></div>
    {matches.length ? <pre>{matches.join("\n")}</pre> : <div className="empty-table"><History /> Нет записей</div>}
  </div>;
}
