import { Search } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import { defaultLayout, defaultShortcuts, layoutModes, shortcutCode, shortcutLabel, useAppearance, type Layout, type Shortcut } from "../appearance";
import { Button, Field, Modal, Panel, Select, Toggle } from "./controls";

export const shortcutNames: Record<Shortcut, string> = {
  palette: "Палитра команд", link: "Поле ссылки", queue: "Очередь", history: "История",
  settings: "Настройки", logs: "Технический журнал", focus: "Focus Mode",
};

export function ResizeHandle({ label, variable, value, min, max, direction, onResize }: {
  label: string;
  variable: string;
  value: number;
  min: number;
  max: number;
  direction: 1 | -1;
  onResize: (value: number) => void;
}) {
  const drag = useRef<{ start: number; width: number; workspace: HTMLElement } | null>(null);
  const clamp = (width: number) => Math.round(Math.max(min, Math.min(max, width)));
  return <div className="resize-handle" role="separator" aria-label={label} aria-orientation="vertical"
    aria-valuemin={min} aria-valuemax={max} aria-valuenow={value} tabIndex={0}
    onPointerDown={event => {
      const workspace = event.currentTarget.closest<HTMLElement>(".workspace");
      if (event.button !== 0 || !workspace) return;
      event.currentTarget.setPointerCapture(event.pointerId);
      drag.current = { start: event.clientX, width: value, workspace };
    }}
    onPointerMove={event => {
      const active = drag.current;
      if (!active) return;
      active.workspace.style.setProperty(variable, `${clamp(active.width + (event.clientX - active.start) * direction)}px`);
    }}
    onPointerUp={event => {
      const active = drag.current;
      if (!active) return;
      drag.current = null;
      const width = clamp(active.width + (event.clientX - active.start) * direction);
      active.workspace.style.setProperty(variable, `${width}px`);
      onResize(width);
    }}
    onLostPointerCapture={() => {
      if (!drag.current) return;
      drag.current.workspace.style.setProperty(variable, `${value}px`);
      drag.current = null;
    }}
    onKeyDown={event => {
      if (!["ArrowLeft", "ArrowRight", "Home", "End"].includes(event.key)) return;
      event.preventDefault();
      const delta = event.key === "ArrowLeft" ? -12 : 12;
      onResize(event.key === "Home" ? min : event.key === "End" ? max : clamp(value + direction * delta));
    }} />;
}

export function WorkspaceSettings() {
  const layout = useAppearance(state => state.layout);
  const change = useAppearance(state => state.setLayout);
  return <Panel title="Рабочее пространство" action={<Button className="small" onClick={() => change(defaultLayout)}>Сбросить компоновку</Button>}>
    <div className="panel-body settings-grid">
      <div className="settings-group">
        <Field label="Компоновка"><Select aria-label="Компоновка" value={layout.mode} onChange={event => change(layoutModes[event.target.value as Layout["mode"]])}>
          <option value="compact">Compact</option><option value="default">Default</option><option value="advanced">Advanced</option>
        </Select></Field>
        <Toggle title="Навигация только иконками" checked={layout.collapsed} onChange={collapsed => change({ collapsed })} />
        <Toggle title="Focus Mode" checked={layout.focus} onChange={focus => change({ focus })} />
      </div>
      <div className="settings-group">
        <Toggle title="Показывать обзор источника" checked={layout.preview} onChange={preview => change({ preview })} />
        <Toggle title="Показывать очередь на экране загрузки" checked={layout.queue} onChange={queue => change({ queue })} />
        <p className="subtle">Ширину навигации и Inspector можно менять за их край мышью или стрелками.</p>
      </div>
    </div>
  </Panel>;
}

export function ShortcutSettings() {
  const shortcuts = useAppearance(state => state.shortcuts);
  const save = useAppearance(state => state.setShortcuts);
  const [recording, setRecording] = useState<Shortcut | null>(null);
  return <Panel title="Горячие клавиши" action={<Button className="small" onClick={() => { save(defaultShortcuts); setRecording(null); }}>Сбросить клавиши</Button>}>
    <div className="panel-body shortcut-editor">
      {(Object.keys(shortcutNames) as Shortcut[]).map(key => <div className="shortcut-row" key={key}>
        <span>{shortcutNames[key]}</span>
        <Button className="small" data-recording={recording === key || undefined}
          aria-label={`Изменить сочетание: ${shortcutNames[key]}`}
          onClick={() => setRecording(key)} onBlur={() => setRecording(null)}
          onKeyDown={event => {
            if (recording !== key || event.key === "Tab") return;
            event.preventDefault();
            event.stopPropagation();
            if (event.key === "Escape") { setRecording(null); return; }
            if (event.key === "Backspace" || event.key === "Delete") {
              save({ ...shortcuts, [key]: "" });
              setRecording(null);
              return;
            }
            const value = shortcutCode(event);
            if (!value) return;
            if (Object.entries(shortcuts).some(([other, existing]) => other !== key && existing === value)) {
              toast.error(`${shortcutLabel(value)} уже используется.`);
              return;
            }
            save({ ...shortcuts, [key]: value });
            setRecording(null);
          }}>{recording === key ? "Нажми сочетание…" : <kbd>{shortcutLabel(shortcuts[key])}</kbd>}</Button>
      </div>)}
      <p className="subtle">Ctrl + буква, цифра, запятая или точка; Shift — по желанию. Delete снимает назначение.</p>
    </div>
  </Panel>;
}

export type Command = { id: string; label: string; hint?: string; run: () => void };
export function CommandPalette({ open, close, commands }: { open: boolean; close: () => void; commands: Command[] }) {
  const [query, setQuery] = useState("");
  const [active, setActive] = useState(0);
  const input = useRef<HTMLInputElement>(null);
  const pending = useRef<(() => void) | null>(null);
  const matches = commands.filter(item => `${item.label} ${item.hint ?? ""}`.toLowerCase().includes(query.trim().toLowerCase()));
  const select = (command: Command | undefined) => {
    if (!command) return;
    pending.current = command.run;
    close();
  };
  useEffect(() => {
    if (!open) { setQuery(""); setActive(0); }
  }, [open]);
  return <Modal open={open} title="Палитра команд" subtitle="Стрелки для выбора, Enter для выполнения." close={close} className="palette"
    initialFocus={() => input.current} afterClose={() => {
      const run = pending.current;
      pending.current = null;
      run?.();
    }}>
    <div className="link-input"><Search /><input ref={input} role="combobox" aria-label="Поиск команды"
      aria-controls="command-results" aria-expanded={open} aria-autocomplete="list" placeholder="Найти команду…"
      aria-activedescendant={matches[active] ? `command-${matches[active].id}` : undefined}
      value={query} onChange={event => { setQuery(event.target.value); setActive(0); }}
      onKeyDown={event => {
        if (event.key === "Enter") { event.preventDefault(); select(matches[active]); }
        if ((event.key === "ArrowDown" || event.key === "ArrowUp") && matches.length) {
          event.preventDefault();
          const index = (active + matches.length + (event.key === "ArrowDown" ? 1 : -1)) % matches.length;
          setActive(index);
          document.getElementById(`command-${matches[index].id}`)?.scrollIntoView({ block: "nearest" });
        }
      }} /></div>
    <ul className="command-list" id="command-results" role="listbox" aria-label="Команды">
      {matches.map((command, index) => <li key={command.id} id={`command-${command.id}`} role="option"
        aria-selected={index === active} onPointerMove={() => setActive(index)} onClick={() => select(command)}>
        <span>{command.label}</span>{command.hint && <kbd>{command.hint}</kbd>}
      </li>)}
    </ul>
    {!matches.length && <p className="subtle" role="status">Команды не найдены.</p>}
  </Modal>;
}
