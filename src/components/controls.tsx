import * as Dialog from "@radix-ui/react-dialog";
import * as Switch from "@radix-ui/react-switch";
import { open } from "@tauri-apps/plugin-dialog";
import { FolderOpen, X } from "lucide-react";
import type { ButtonHTMLAttributes, ReactNode, SelectHTMLAttributes } from "react";
import { report } from "../api";

export function Button({ children, className = "", type = "button", ...props }: ButtonHTMLAttributes<HTMLButtonElement>) {
  return <button type={type} className={`button ${className}`} {...props}>{children}</button>;
}

export function Field({ label, children }: { label: string; children: ReactNode }) {
  return <label className="field"><span>{label}</span>{children}</label>;
}

export function Select(props: SelectHTMLAttributes<HTMLSelectElement>) {
  return <select {...props} className={`select ${props.className ?? ""}`} />;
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
  return <div className="folder-field">
    <input aria-label="Папка сохранения" value={value} onChange={event => onChange(event.target.value)} />
    <Button title="Выбрать папку" onClick={() => void chooseFolder(value).then(path => { if (path) onChange(path); }).catch(report)}>
      <FolderOpen /> Обзор
    </Button>
  </div>;
}

export function Panel({ title, action, children, className = "" }: { title: string; action?: ReactNode; children: ReactNode; className?: string }) {
  return <section className={`panel ${className}`}>
    <header className="panel-title"><h2>{title}</h2>{action}</header>
    {children}
  </section>;
}

export function Modal({ title, subtitle, close, children }: { title: string; subtitle: string; close: () => void; children: ReactNode }) {
  return <Dialog.Root open onOpenChange={value => { if (!value) close(); }}>
    <Dialog.Portal>
      <Dialog.Overlay className="modal-overlay" />
      <Dialog.Content className="modal">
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
