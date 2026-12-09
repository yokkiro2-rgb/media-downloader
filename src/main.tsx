import "@fontsource/inter/cyrillic-400.css";
import "@fontsource/inter/latin-400.css";
import "@fontsource/inter/cyrillic-600.css";
import "@fontsource/inter/latin-600.css";
import "@fontsource/jetbrains-mono/cyrillic-400.css";
import "@fontsource/jetbrains-mono/latin-400.css";
import "./style.css";
import { AudioLines, Clock3, Command as CommandIcon, Download, Focus, ListOrdered, PanelLeftClose, PanelLeftOpen, PanelTopClose, PanelsTopLeft, Settings2, Terminal } from "lucide-react";
import { AnimatePresence, LazyMotion, domAnimation, m, useReducedMotion } from "motion/react";
import { lazy, Suspense, useEffect, useRef, useState, type CSSProperties } from "react";
import { createRoot } from "react-dom/client";
import { Toaster, toast } from "sonner";
import { api, report } from "./api";
import { applyTheme, shortcutCode, shortcutLabel, useAppearance, useTheme, type Shortcut } from "./appearance";
import { Button, closeHints, Hint, Tooltips } from "./components/controls";
import { Downloader } from "./components/downloader";
import { Inspector, Player } from "./components/inspector";
import { CommandPalette, ResizeHandle, type Command } from "./components/workspace";
import { useStudio } from "./store";

const loadPages = () => import("./components/pages");
const HistoryPage = lazy(() => loadPages().then(({ HistoryPage }) => ({ default: HistoryPage })));
const LogsWindow = lazy(() => loadPages().then(({ LogsWindow }) => ({ default: LogsWindow })));
const PresetsPage = lazy(() => loadPages().then(({ PresetsPage }) => ({ default: PresetsPage })));
const QueuePage = lazy(() => loadPages().then(({ QueuePage }) => ({ default: QueuePage })));
const SettingsPage = lazy(() => loadPages().then(({ SettingsPage }) => ({ default: SettingsPage })));
const navigation = [
  { id: "downloader", name: "Загрузка", code: "01", label: "ИСТОЧНИК / ВЫВОД", icon: Download },
  { id: "queue", name: "Очередь", code: "02", label: "ЗАДАЧИ / ПРОГРЕСС", icon: ListOrdered },
  { id: "history", name: "История", code: "03", label: "АРХИВ / ФАЙЛЫ", icon: Clock3 },
  { id: "presets", name: "Пресеты", code: "04", label: "ШАБЛОНЫ / ФОРМАТЫ", icon: PanelsTopLeft },
  { id: "settings", name: "Настройки", code: "05", label: "СИСТЕМА / ОФОРМЛЕНИЕ", icon: Settings2 },
] as const;

function toggleFocus() {
  const state = useAppearance.getState();
  state.setLayout({ focus: !state.layout.focus });
}
function focusLink() {
  useStudio.getState().navigate("downloader");
  requestAnimationFrame(() => window.dispatchEvent(new Event("media-focus-link")));
}

function Studio() {
  const settings = useStudio(state => state.settings);
  const page = useStudio(state => state.page);
  const engine = useStudio(state => state.engine);
  const jobs = useStudio(state => state.jobs);
  const version = useStudio(state => state.version);
  const inspected = useStudio(state => state.inspectedJob);
  const player = useStudio(state => state.playerJob);
  const layout = useAppearance(state => state.layout);
  const shortcuts = useAppearance(state => state.shortcuts);
  const theme = useTheme();
  const [palette, setPalette] = useState(false);
  const surface = useRef<HTMLElement>(null);
  const lastInspected = useRef<string | null>(null);
  const reducedMotion = useReducedMotion();
  const duration = reducedMotion ? 0 : (theme?.motion ?? 100) / 100;
  const collapsed = layout.collapsed || layout.focus;
  const section = navigation.find(item => item.id === page)!;
  const queue = Object.values(jobs);
  const active = queue.filter(job => ["preparing", "downloading", "converting", "saving"].includes(job.phase)).length;
  const waiting = queue.filter(job => job.phase === "queued").length;

  useEffect(() => {
    let mounted = true;
    void api.subscribe(event => {
      if (!mounted) return;
      if (event.event === "job") {
        const previous = useStudio.getState().jobs[event.data.id];
        useStudio.getState().updateJob(event.data);
        if (event.data.phase === "failed" && previous?.phase !== "failed") toast.error(`Ошибка: ${event.data.title}`);
        if (event.data.phase === "completed" && previous?.phase !== "completed") toast.success(`Сохранено: ${event.data.title}`);
      }
      if (event.event === "resultUpdated") useStudio.getState().updateJob(event.data);
      if (event.event === "problem") report(event.data);
    }).then(async snapshot => {
      if (!mounted) return;
      useStudio.getState().hydrate(snapshot);
      const engine = await api.engine();
      if (!mounted) return;
      useStudio.getState().setEngine(engine);
      if (snapshot.settings.automaticUpdates && engine.ready) {
        try {
          const latest = await api.engineCheck();
          if (mounted) useStudio.getState().setEngine({ ...useStudio.getState().engine ?? engine, latest });
        } catch (error) {
          if (mounted) toast.info(`Проверка обновлений недоступна: ${String(error)}`);
        }
      }
    }).catch(report);
    return () => { mounted = false; };
  }, []);

  useEffect(() => {
    applyTheme(settings?.theme ?? "system", theme);
  }, [settings?.theme, theme]);
  useEffect(() => { closeHints(); }, [page, inspected, palette]);
  useEffect(() => { if (surface.current) surface.current.scrollTop = 0; }, [page]);
  useEffect(() => {
    if (inspected) {
      lastInspected.current = inspected.id;
    } else if (lastInspected.current) {
      const id = CSS.escape(lastInspected.current);
      const target = Array.from(document.querySelectorAll<HTMLElement>(`[data-inspect-id="${id}"]`))
        .find(node => node.getClientRects().length);
      (target ?? document.querySelector<HTMLElement>(".nav-item[aria-current]"))?.focus({ preventScroll: true });
      lastInspected.current = null;
    }
  }, [inspected]);

  useEffect(() => {
    const keydown = (event: KeyboardEvent) => {
      if (event.defaultPrevented || event.isComposing) return;
      const code = shortcutCode(event);
      const state = useStudio.getState();
      const matching = code && (Object.keys(shortcuts) as Shortcut[]).find(key => shortcuts[key] === code);
      if (matching === "palette" && palette) { event.preventDefault(); setPalette(false); return; }
      if (document.querySelector('[role="dialog"][data-state="open"], .menu[data-state="open"]')) return;
      if (event.key === "Escape" && state.inspectedJob) { event.preventDefault(); state.inspectJob(null); return; }
      if (!matching) return;
      event.preventDefault();
      if (event.repeat) return;
      if (matching === "palette") setPalette(true);
      else if (matching === "link") focusLink();
      else if (matching === "logs") void api.logsWindow().catch(report);
      else if (matching === "focus") toggleFocus();
      else state.navigate(matching);
    };
    window.addEventListener("keydown", keydown);
    return () => window.removeEventListener("keydown", keydown);
  }, [shortcuts, palette]);

  const commands: Command[] = [
    { id: "link", label: "Перейти к полю ссылки", hint: shortcutLabel(shortcuts.link), run: focusLink },
    ...navigation.map(item => ({
      id: item.id, label: `Открыть раздел «${item.name}»`,
      hint: item.id === "queue" || item.id === "history" || item.id === "settings" ? shortcutLabel(shortcuts[item.id]) : undefined,
      run: () => useStudio.getState().navigate(item.id),
    })),
    { id: "theme", label: "Открыть Theme Studio", run: useStudio.getState().showThemeStudio },
    { id: "focus", label: layout.focus ? "Выйти из Focus Mode" : "Включить Focus Mode", hint: shortcutLabel(shortcuts.focus), run: toggleFocus },
    { id: "sidebar", label: layout.collapsed ? "Развернуть навигацию" : "Свернуть навигацию", run: () => useAppearance.getState().setLayout({ collapsed: !layout.collapsed, focus: false }) },
    { id: "logs", label: "Открыть технический журнал", hint: shortcutLabel(shortcuts.logs), run: () => void api.logsWindow().catch(report) },
  ];

  return <div className="frame" data-layout={layout.mode} data-focus={layout.focus} data-player={Boolean(player)}>
    <header className="app-header">
      <div className="brand"><div className="brand-icon"><AudioLines /></div><strong>MEDIA DOWNLOADER</strong></div>
      <span className="app-caption mono">MEDIA TOOL / YT + SC</span>
      <span className="signal-mark" aria-hidden="true"><span /><span /><span /></span>
      <div className="header-actions">
        <Button className="small command-trigger" title="Открыть палитру команд" onClick={() => setPalette(true)}>
          <CommandIcon /><span>Команды</span>{shortcuts.palette && <kbd>{shortcutLabel(shortcuts.palette)}</kbd>}
        </Button>
        <Button className="icon small flat" title="Focus Mode" aria-label="Focus Mode" aria-pressed={layout.focus} onClick={toggleFocus}><Focus /></Button>
        <Button className="icon small flat" title="Технический журнал" aria-label="Технический журнал" onClick={() => void api.logsWindow().catch(report)}><Terminal /></Button>
        <Button className="icon small flat" title="Свернуть в трей" aria-label="Свернуть в трей" onClick={() => void api.hide().catch(report)}><PanelTopClose /></Button>
      </div>
    </header>
    <div className="workspace" data-collapsed={collapsed} data-inspector={Boolean(inspected)}
      style={{ "--sidebar-width": `${layout.sidebar}px`, "--inspector-width": `${layout.inspector}px` } as CSSProperties}>
      <nav className="sidebar" aria-label="Разделы">
        <div className="sidebar-head">
          <span className="sidebar-label mono">РАЗДЕЛЫ</span>
          <Button className="icon small flat" title={collapsed ? "Развернуть навигацию" : "Свернуть навигацию"}
            aria-label={collapsed ? "Развернуть навигацию" : "Свернуть навигацию"}
            onClick={() => useAppearance.getState().setLayout(layout.focus ? { focus: false, collapsed: false } : { collapsed: !layout.collapsed })}>
            {collapsed ? <PanelLeftOpen /> : <PanelLeftClose />}
          </Button>
        </div>
        {navigation.map(({ id, name, icon: Icon }) => <Hint key={id} text={name}><button type="button" className="nav-item"
          aria-label={name} aria-current={page === id ? "page" : undefined} onClick={() => useStudio.getState().navigate(id)}>
          <Icon /><span className="nav-name">{name}</span>{id === "queue" && active + waiting > 0 && <span className="nav-count mono">{active + waiting}</span>}
        </button></Hint>)}
        {!collapsed && <ResizeHandle label="Ширина навигации" variable="--sidebar-width" value={layout.sidebar}
          min={124} max={250} direction={1} onResize={sidebar => useAppearance.getState().setLayout({ sidebar })} />}
      </nav>
      <main className="surface" id="workspace" ref={surface}>
        <div className="section-heading" data-code={section.code}>
          <div className="section-index mono">{section.code}</div>
          <h1>{section.name}</h1>
          <span className="section-label mono">{layout.focus ? "FOCUS MODE" : section.label}</span>
        </div>
        {!settings && <div className="empty-table">Открытие хранилища…</div>}
        {settings && <>
          <div hidden={page !== "downloader"} className="downloader-route"><Downloader settings={settings} jobs={queue} /></div>
          {page !== "downloader" && <m.div key={page} className="routed-page"
            initial={duration ? { opacity: 0.65, y: 3 } : false} animate={{ opacity: 1, y: 0 }} transition={{ duration: 0.14 * duration }}>
            <Suspense fallback={<div className="empty-table">Открытие раздела…</div>}>
              {page === "queue" && <QueuePage jobs={queue} />}
              {page === "history" && <HistoryPage />}
              {page === "presets" && <PresetsPage settings={settings} />}
              {page === "settings" && <SettingsPage settings={settings} />}
            </Suspense>
          </m.div>}
        </>}
      </main>
      <AnimatePresence initial={false}>
        {inspected && <m.aside className="inspector" key="inspector" aria-labelledby="inspector-title"
          initial={{ x: duration ? "100%" : 0 }} animate={{ x: 0 }} exit={{ x: duration ? "100%" : 0 }}
          transition={{ duration: 0.19 * duration, ease: [0.2, 0.7, 0.3, 1] }}>
          <ResizeHandle label="Ширина Inspector" variable="--inspector-width" value={layout.inspector}
            min={285} max={500} direction={-1} onResize={inspector => useAppearance.getState().setLayout({ inspector })} />
          <Inspector key={inspected.id} job={inspected} />
        </m.aside>}
      </AnimatePresence>
    </div>
    {player && <Player key={player.id} job={player} />}
    <footer className="status-bar">
      <span className="status-engine"><i data-ready={engine?.ready ?? false} />
        {engine?.ready ? "Движок готов" : engine ? "Ошибка движка" : "Проверка движка"}
      </span>
      <span className="mono hide-narrow">yt-dlp{engine?.current ? ` ${engine.current}` : ""} · FFmpeg</span>
      {engine?.latest && engine.latest > engine.current && <button className="status-link" type="button" onClick={() => useStudio.getState().navigate("settings")}>Доступно обновление</button>}
      <span className="right-status mono">{active ? `${active} в работе · ${waiting} в очереди` : `${waiting} в очереди`}</span>
      <span className="version mono">v{version || "—"}</span>
    </footer>
    <CommandPalette open={palette} close={() => setPalette(false)} commands={commands} />
  </div>;
}

const root = document.getElementById("root");
if (!root) throw new Error("Не найден корневой элемент.");
createRoot(root).render(<Tooltips delayDuration={420} skipDelayDuration={180}>
  <LazyMotion features={domAnimation} strict>
    <Suspense fallback={<div className="empty-table">Открытие окна…</div>}>
      {new URLSearchParams(location.search).has("logs") ? <LogsWindow /> : <Studio />}
    </Suspense>
  </LazyMotion>
  <Toaster position="bottom-right" closeButton visibleToasts={3} duration={4200} />
</Tooltips>);
