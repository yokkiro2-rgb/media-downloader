import "@fontsource/inter/cyrillic-400.css";
import "@fontsource/inter/latin-400.css";
import "@fontsource/inter/cyrillic-600.css";
import "@fontsource/inter/latin-600.css";
import "@fontsource/jetbrains-mono/cyrillic-400.css";
import "@fontsource/jetbrains-mono/latin-400.css";
import "./style.css";
import { AudioLines, Clock3, Download, ListOrdered, PanelsTopLeft, Settings2, Terminal, PanelTopClose } from "lucide-react";
import { motion, useReducedMotion } from "motion/react";
import { useEffect } from "react";
import { createRoot } from "react-dom/client";
import { Toaster, toast } from "sonner";
import { api, report } from "./api";
import { Button } from "./components/controls";
import { Downloader } from "./components/downloader";
import { HistoryPage, LogsWindow, PresetsPage, QueuePage, SettingsPage } from "./components/pages";
import { useStudio } from "./store";
import type { Page } from "./types";

const navigation = [
  { id: "downloader", name: "Загрузка", icon: Download },
  { id: "queue", name: "Очередь", icon: ListOrdered },
  { id: "history", name: "История", icon: Clock3 },
  { id: "presets", name: "Пресеты", icon: PanelsTopLeft },
  { id: "settings", name: "Настройки", icon: Settings2 },
] as const;

function Studio() {
  const settings = useStudio(state => state.settings);
  const page = useStudio(state => state.page);
  const engine = useStudio(state => state.engine);
  const jobs = useStudio(state => state.jobs);
  const version = useStudio(state => state.version);
  const reducedMotion = useReducedMotion();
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
    document.documentElement.dataset.theme = settings?.theme ?? "system";
  }, [settings?.theme]);

  useEffect(() => {
    const keydown = (event: KeyboardEvent) => {
      if (!event.ctrlKey || event.altKey || event.metaKey) return;
      const key = event.code;
      if (key === "KeyL" && event.shiftKey) {
        event.preventDefault();
        void api.logsWindow().catch(report);
      } else if (!event.shiftKey && key === "KeyL") {
        event.preventDefault();
        useStudio.getState().navigate("downloader");
        requestAnimationFrame(() => window.dispatchEvent(new Event("media-focus-link")));
      } else if (!event.shiftKey) {
        const pages: Record<string, Page> = { KeyJ: "queue", KeyH: "history", Comma: "settings" };
        if (pages[key]) { event.preventDefault(); useStudio.getState().navigate(pages[key]); }
      }
    };
    window.addEventListener("keydown", keydown);
    return () => window.removeEventListener("keydown", keydown);
  }, []);

  return <div className="frame">
    <header className="app-header">
      <div className="brand"><div className="brand-icon"><AudioLines /></div><strong>MEDIA DOWNLOADER</strong></div>
      <span className="app-caption">YouTube & SoundCloud</span>
      <div className="header-actions">
        <Button className="icon small flat" title="Технический журнал" aria-label="Технический журнал" onClick={() => void api.logsWindow().catch(report)}><Terminal /></Button>
        <Button className="icon small flat" title="Свернуть в трей" aria-label="Свернуть в трей" onClick={() => void api.hide().catch(report)}><PanelTopClose /></Button>
      </div>
    </header>
    <div className="workspace">
      <nav className="sidebar" aria-label="Разделы">
        {navigation.map(({ id, name, icon: Icon }) => <button key={id} type="button" className="nav-item"
          aria-current={page === id ? "page" : undefined} onClick={() => useStudio.getState().navigate(id)}>
          <Icon /><span>{name}</span>{id === "queue" && active + waiting > 0 && <span className="nav-count mono">{active + waiting}</span>}
        </button>)}
      </nav>
      <main className="surface" id="workspace">
        {!settings && <div className="empty-table">Открытие хранилища…</div>}
        {settings && <>
          <div hidden={page !== "downloader"}><Downloader settings={settings} jobs={queue} /></div>
          {page !== "downloader" && <motion.div key={page} className="routed-page"
            initial={reducedMotion ? false : { opacity: 0.94 }} animate={{ opacity: 1 }} transition={{ duration: 0.12 }}>
            {page === "queue" && <QueuePage jobs={queue} />}
            {page === "history" && <HistoryPage />}
            {page === "presets" && <PresetsPage settings={settings} />}
            {page === "settings" && <SettingsPage settings={settings} />}
          </motion.div>}
        </>}
      </main>
    </div>
    <footer className="status-bar">
      <span className="status-engine"><i data-ready={engine?.ready ?? false} />
        {engine?.ready ? "Движок готов" : engine ? "Ошибка движка" : "Проверка движка"}
      </span>
      <span className="mono hide-narrow">yt-dlp{engine?.current ? ` ${engine.current}` : ""} · FFmpeg</span>
      {engine?.latest && engine.latest > engine.current && <button className="status-link" type="button" onClick={() => useStudio.getState().navigate("settings")}>Доступно обновление</button>}
      <span className="right-status mono">{active ? `${active} в работе · ${waiting} в очереди` : `${waiting} в очереди`}</span>
      <span className="version mono">v{version || "—"}</span>
    </footer>
  </div>;
}

const root = document.getElementById("root");
if (!root) throw new Error("Не найден корневой элемент.");
createRoot(root).render(<>
  {new URLSearchParams(location.search).has("logs") ? <LogsWindow /> : <Studio />}
  <Toaster position="bottom-right" closeButton visibleToasts={3} duration={4200} />
</>);
