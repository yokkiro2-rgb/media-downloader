import { Download, Palette, Upload } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import { report } from "../api";
import { colorLabels, legacyTheme, readTheme, themeRanges, themes, useAppearance, type Theme } from "../appearance";
import { useStudio } from "../store";
import type { Settings } from "../types";
import { Button, Field, Modal, Panel, Select, Toggle } from "./controls";

export function ThemeStudio({ base }: { base: Settings["theme"] }) {
  const active = useAppearance(state => state.themeId);
  const custom = useAppearance(state => state.custom);
  const target = useStudio(state => state.settingsTarget);
  const [editing, setEditing] = useState<string | null>(null);
  const [draft, setDraft] = useState<Theme | null>(null);
  const [preview, setPreview] = useState(true);
  const [removing, setRemoving] = useState(false);
  const file = useRef<HTMLInputElement>(null);
  const controls = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (target !== "theme") return;
    const frame = requestAnimationFrame(() => {
      controls.current?.closest("section")?.scrollIntoView({ block: "start" });
      controls.current?.querySelector("button")?.focus({ preventScroll: true });
      useStudio.getState().clearSettingsTarget();
    });
    return () => cancelAnimationFrame(frame);
  }, [target]);
  useEffect(() => {
    useAppearance.getState().setPreview(preview ? draft : null);
    return () => useAppearance.getState().setPreview(null);
  }, [draft, preview]);

  const chosen = custom[active] ?? themes[active] ?? legacyTheme(base);
  const edit = () => {
    setEditing(custom[active] ? active : null);
    setDraft({ ...chosen, name: custom[active] ? chosen.name : `${chosen.name} · копия` });
    setPreview(true);
  };
  async function importTheme(source: File) {
    try {
      if (source.size > 64 * 1024) throw new Error("Размер файла темы превышает 64 КиБ.");
      const theme = readTheme(JSON.parse(await source.text()));
      setEditing(null);
      setDraft(theme);
      setPreview(true);
    } catch (error) { report(error); }
  }
  function exportTheme() {
    try {
      const value = readTheme({ version: 1, theme: draft ?? chosen });
      const url = URL.createObjectURL(new Blob([JSON.stringify({ version: 1, theme: value }, null, 2)], { type: "application/json" }));
      const link = document.createElement("a");
      link.href = url;
      link.download = `${value.name.replace(/[\\/:*?"<>|]/g, "_")}.json`;
      link.click();
      window.setTimeout(() => URL.revokeObjectURL(url), 1000);
    } catch (error) { report(error); }
  }
  return <Panel title="Theme Studio" className="theme-studio" action={<span className="mono subtle">ЦВЕТ / РИТМ / МАСШТАБ</span>}>
    <div className="panel-body settings-group" ref={controls}>
      <div className="theme-bar">
        <Field label="Активная тема"><Select aria-label="Активная тема" value={active} onChange={event => {
          useAppearance.getState().setTheme(event.target.value);
          setDraft(null);
        }}>
          <option value="legacy">Тема из основных настроек</option>
          {Object.entries({ ...themes, ...custom }).map(([id, value]) => <option value={id} key={id}>{value.name}</option>)}
        </Select></Field>
        <Button onClick={edit}><Palette /> {custom[active] ? "Редактировать" : "Создать копию"}</Button>
        <Button onClick={() => file.current?.click()}><Upload /> Импорт JSON</Button>
        <Button onClick={exportTheme}><Download /> Экспорт JSON</Button>
        <input ref={file} type="file" accept=".json,application/json" hidden onChange={event => {
          const source = event.target.files?.[0];
          event.target.value = "";
          if (source) void importTheme(source);
        }} />
      </div>
      <div className="theme-swatches" aria-hidden="true">
        {[chosen.colors.accent, chosen.colors.signal, chosen.colors.chrome, chosen.colors.panel, chosen.colors.text].map((color, index) =>
          <span key={index} style={{ backgroundColor: color }} />)}
      </div>
      {draft && <form className="theme-form" onSubmit={event => {
        event.preventDefault();
        try {
          const value = readTheme({ version: 1, theme: draft });
          useAppearance.getState().saveTheme(editing ?? `custom-${crypto.randomUUID()}`, value);
          setDraft(null);
          toast.success("Тема сохранена");
        } catch (error) { report(error); }
      }}>
        <div className="theme-bar">
          <Field label="Имя темы"><input value={draft.name} required maxLength={48} onChange={event => setDraft({ ...draft, name: event.target.value })} /></Field>
          <Toggle title="Живой предпросмотр" checked={preview} onChange={setPreview} />
          <Toggle title="Тёмные системные элементы" checked={draft.dark} onChange={dark => setDraft({ ...draft, dark })} />
        </div>
        <div className="theme-colors">
          {(Object.keys(colorLabels) as (keyof Theme["colors"])[]).map(key => <Field label={colorLabels[key]} key={key}>
            <input type="color" value={draft.colors[key]} onChange={event => setDraft({ ...draft, colors: { ...draft.colors, [key]: event.target.value } })} />
          </Field>)}
        </div>
        <div className="control-grid">
          {(Object.keys(themeRanges) as (keyof typeof themeRanges)[]).map(key => {
            const { label, min, max, unit } = themeRanges[key];
            return <Field label={`${label} · ${draft[key]}${unit}`} key={key}>
              <input type="range" min={min} max={max} value={draft[key]} onChange={event => setDraft({ ...draft, [key]: Number(event.target.value) })} />
            </Field>;
          })}
        </div>
        <div className="modal-actions"><Button onClick={() => setDraft(null)}>Отмена</Button>
          <Button className="primary" type="submit">Сохранить тему</Button></div>
      </form>}
      {!draft && custom[active] && <div><Button className="small" onClick={() => setRemoving(true)}>Удалить тему</Button></div>}
      <Modal open={removing} title="Удалить тему" subtitle={`Тема «${chosen.name}» будет удалена из Theme Studio.`} close={() => setRemoving(false)}>
        <div className="modal-actions"><Button onClick={() => setRemoving(false)}>Отмена</Button>
          <Button className="primary" onClick={() => {
            setRemoving(false);
            useAppearance.getState().removeTheme(active);
          }}>Удалить</Button></div>
      </Modal>
    </div>
  </Panel>;
}
