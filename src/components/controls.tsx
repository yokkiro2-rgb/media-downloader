import * as Collapsible from "@radix-ui/react-collapsible";
import * as Dialog from "@radix-ui/react-dialog";
import * as Dropdown from "@radix-ui/react-dropdown-menu";
import * as SelectPrimitive from "@radix-ui/react-select";
import * as Switch from "@radix-ui/react-switch";
import * as Tooltip from "@radix-ui/react-tooltip";
import { open } from "@tauri-apps/plugin-dialog";
import { Check, ChevronDown, ChevronUp, FolderOpen, Star, X } from "lucide-react";
import { Children, cloneElement, isValidElement, useEffect, useRef, useState, type ButtonHTMLAttributes, type FocusEvent, type MouseEvent as ReactMouseEvent, type PointerEvent as ReactPointerEvent, type ReactNode } from "react";
import { report } from "../api";
import { useAppearance } from "../appearance";

export const Tooltips = Tooltip.Provider;

const closeHintsEvent = "media-downloader:close-hints";
export function closeHints() {
  window.dispatchEvent(new Event(closeHintsEvent));
}

export function Hint({ text, children }: { text: string; children: React.ReactElement }) {
  const [open, setOpen] = useState(false);
  const timer = useRef<number | null>(null);

  const cancel = () => {
    if (timer.current !== null) window.clearTimeout(timer.current);
    timer.current = null;
  };
  const hide = () => { cancel(); setOpen(false); };
  const show = (delay = 420) => {
    cancel();
    timer.current = window.setTimeout(() => setOpen(true), delay);
  };

  useEffect(() => {
    const close = () => hide();
    window.addEventListener(closeHintsEvent, close);
    window.addEventListener("pointerdown", close, true);
    window.addEventListener("blur", close);
    return () => {
      window.removeEventListener(closeHintsEvent, close);
      window.removeEventListener("pointerdown", close, true);
      window.removeEventListener("blur", close);
      cancel();
    };
  }, []);

  const trigger = Children.only(children) as React.ReactElement<React.HTMLAttributes<HTMLElement>>;
  const props = trigger.props;
  return <Tooltip.Root open={open} onOpenChange={next => { if (!next) hide(); }} disableHoverableContent>
    <Tooltip.Trigger asChild>{cloneElement(trigger, {
      onPointerEnter: (event: ReactPointerEvent<HTMLElement>) => { props.onPointerEnter?.(event); show(); },
      onPointerLeave: (event: ReactPointerEvent<HTMLElement>) => { props.onPointerLeave?.(event); hide(); },
      onPointerDown: (event: ReactPointerEvent<HTMLElement>) => { props.onPointerDown?.(event); hide(); },
      onFocus: (event: FocusEvent<HTMLElement>) => {
        props.onFocus?.(event);
        if (event.currentTarget.matches(":focus-visible")) show(0); else hide();
      },
      onBlur: (event: FocusEvent<HTMLElement>) => { props.onBlur?.(event); hide(); },
      onClick: (event: ReactMouseEvent<HTMLElement>) => { props.onClick?.(event); hide(); },
    })}</Tooltip.Trigger>
    <Tooltip.Portal><Tooltip.Content sideOffset={5} collisionPadding={8} className="tooltip">{text}</Tooltip.Content></Tooltip.Portal>
  </Tooltip.Root>;
}

export function Button({ children, className = "", type = "button", title, ...props }: ButtonHTMLAttributes<HTMLButtonElement>) {
  const button = <button type={type} className={`button ${className}`} {...props}>{children}</button>;
  return title ? <Hint text={title}>{button}</Hint> : button;
}

export function Field({ label, children }: { label: string; children: ReactNode }) {
  return <label className="field"><span>{label}</span>{children}</label>;
}

export function Select({ value, onChange, disabled, children, "aria-label": label }: {
  value: string | number;
  onChange: (event: { target: { value: string } }) => void;
  disabled?: boolean;
  children: ReactNode;
  "aria-label"?: string;
}) {
  const options = Children.toArray(children).flatMap(child => {
    if (!isValidElement<{ value: string | number; children: ReactNode; disabled?: boolean }>(child) || child.type !== "option") return [];
    return [{ ...child.props, key: child.key }];
  });
  return <SelectPrimitive.Root value={`v:${value}`} onValueChange={next => onChange({ target: { value: next.slice(2) } })} disabled={disabled}>
    <SelectPrimitive.Trigger className="select" aria-label={label}>
      <SelectPrimitive.Value /><SelectPrimitive.Icon><ChevronDown /></SelectPrimitive.Icon>
    </SelectPrimitive.Trigger>
    <SelectPrimitive.Portal>
      <SelectPrimitive.Content position="popper" sideOffset={4} collisionPadding={8} className="menu select-menu">
        <SelectPrimitive.ScrollUpButton className="select-scroll"><ChevronUp /></SelectPrimitive.ScrollUpButton>
        <SelectPrimitive.Viewport>
          {options.map(option => <SelectPrimitive.Item className="menu-item" key={option.key} value={`v:${option.value}`} disabled={option.disabled}>
            <SelectPrimitive.ItemText>{option.children}</SelectPrimitive.ItemText>
            <SelectPrimitive.ItemIndicator><Check size={14} /></SelectPrimitive.ItemIndicator>
          </SelectPrimitive.Item>)}
        </SelectPrimitive.Viewport>
        <SelectPrimitive.ScrollDownButton className="select-scroll"><ChevronDown /></SelectPrimitive.ScrollDownButton>
      </SelectPrimitive.Content>
    </SelectPrimitive.Portal>
  </SelectPrimitive.Root>;
}

export function Menu({ label, icon, children }: { label: string; icon: ReactNode; children: ReactNode }) {
  return <Dropdown.Root>
    <Hint text={label}><Dropdown.Trigger className="button icon small" aria-label={label}>{icon}</Dropdown.Trigger></Hint>
    <Dropdown.Portal><Dropdown.Content align="end" sideOffset={4} collisionPadding={8} className="menu">{children}</Dropdown.Content></Dropdown.Portal>
  </Dropdown.Root>;
}

export function MenuItem({ children, onSelect }: { children: ReactNode; onSelect: () => void }) {
  return <Dropdown.Item className="menu-item" onSelect={onSelect}>{children}</Dropdown.Item>;
}

export function Disclosure({ label, children, defaultOpen = false }: { label: string; children: ReactNode; defaultOpen?: boolean }) {
  return <Collapsible.Root className="advanced" defaultOpen={defaultOpen}>
    <Collapsible.Trigger className="disclosure-trigger"><ChevronDown /> {label}</Collapsible.Trigger>
    <Collapsible.Content className="disclosure-content">{children}</Collapsible.Content>
  </Collapsible.Root>;
}

export function Toggle({ title, checked, onChange, disabled }: { title: string; checked: boolean; onChange: (value: boolean) => void; disabled?: boolean }) {
  return <label className="toggle">
    <Switch.Root className="switch" checked={checked} onCheckedChange={onChange} disabled={disabled} aria-label={title}>
      <Switch.Thumb className="switch-thumb" />
    </Switch.Root>
    <span>{title}</span>
  </label>;
}

export async function chooseFolder(defaultPath: string) {
  const picked = await open({ directory: true, multiple: false, defaultPath: defaultPath || undefined, title: "Папка сохранения" });
  return typeof picked === "string" ? picked : null;
}

export function FolderField({ value, onChange }: { value: string; onChange: (value: string) => void }) {
  const favorites = useAppearance(state => state.favorites);
  const favorite = favorites.some(path => path.toLowerCase() === value.trim().toLowerCase());
  return <div className="folder-field">
    <input aria-label="Папка сохранения" value={value} onChange={event => onChange(event.target.value)} />
    <Button title="Выбрать папку" onClick={() => void chooseFolder(value).then(path => { if (path) onChange(path); }).catch(report)}>
      <FolderOpen /> Обзор
    </Button>
    <Menu label="Избранные папки" icon={<Star fill={favorite ? "currentColor" : "none"} />}>
      {value.trim() && <MenuItem onSelect={() => useAppearance.getState().toggleFavorite(value)}>
        {favorite ? "Убрать текущую из избранного" : "Добавить текущую в избранное"}
      </MenuItem>}
      {favorites.map(path => <MenuItem key={path} onSelect={() => onChange(path)}><FolderOpen size={14} /><span title={path}>{path}</span></MenuItem>)}
      {!value.trim() && !favorites.length && <Dropdown.Label className="menu-label">Нет избранных папок</Dropdown.Label>}
    </Menu>
  </div>;
}

export function Panel({ title, action, children, className = "" }: { title: string; action?: ReactNode; children: ReactNode; className?: string }) {
  return <section className={`panel ${className}`}>
    <header className="panel-title"><h2>{title}</h2>{action}</header>
    {children}
  </section>;
}

export function Modal({ title, subtitle, close, children, open = true, className = "", initialFocus, afterClose }: {
  title: string; subtitle: string; close: () => void; children: ReactNode; open?: boolean; className?: string;
  initialFocus?: () => HTMLElement | null; afterClose?: () => void;
}) {
  const [origin, setOrigin] = useState<Element | null>(() => document.activeElement);
  return <Dialog.Root open={open} onOpenChange={value => { if (!value) close(); }}>
    <Dialog.Portal>
      <Dialog.Overlay className="modal-overlay" />
      <Dialog.Content className={`modal ${className}`} onOpenAutoFocus={event => {
        setOrigin(document.activeElement);
        const target = initialFocus?.();
        if (target) { event.preventDefault(); target.focus(); }
      }}
        onCloseAutoFocus={event => {
          if (origin instanceof HTMLElement && origin.isConnected && origin !== document.body) {
            event.preventDefault();
            origin.focus({ preventScroll: true });
          }
          afterClose?.();
        }}>
        <header className="panel-title">
          <Dialog.Title>{title}</Dialog.Title>
          <Dialog.Close asChild><Button className="small icon" aria-label="Закрыть" title="Закрыть"><X /></Button></Dialog.Close>
        </header>
        <Dialog.Description className="modal-description">{subtitle}</Dialog.Description>
        <div className="modal-content">{children}</div>
      </Dialog.Content>
    </Dialog.Portal>
  </Dialog.Root>;
}
