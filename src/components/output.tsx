import type { AudioCodec, Format, Mode, Output, VideoCodec } from "../types";
import { Disclosure, Field, FolderField, Select, Toggle } from "./controls";

export const audioFormats: Format[] = ["original", "mp3", "m4a", "opus", "flac", "wav"];
export const videoFormats: Format[] = ["original", "mp4", "mkv", "webm"];
export const formatNames: Record<Format, string> = {
  original: "Original", mp3: "MP3", m4a: "M4A", opus: "Opus", flac: "FLAC", wav: "WAV",
  mp4: "MP4", mkv: "MKV", webm: "WebM",
};
const emptyOutput: Output = {
  mode: "audio", format: "original", audioCodec: "auto", videoCodec: "copy", bitrate: null,
  sampleRate: null, pcmBits: 16, height: null, metadata: true, cover: true, destination: "", filename: "{title}",
};

export function defaultOutput(destination = "", filename = "{title}"): Output {
  return { ...emptyOutput, destination, filename };
}

export function changeMode(output: Output, mode: Mode): Output {
  const formats = mode === "audio" ? audioFormats : videoFormats;
  if (formats.includes(output.format)) return { ...output, mode };
  return changeFormat({ ...output, mode }, mode === "audio" ? "original" : "mkv");
}

function changeFormat(output: Output, format: Format): Output {
  return { ...output, format, bitrate: null, sampleRate: null, audioCodec: "auto", videoCodec: "copy" };
}

function audioOptions(format: Format): AudioCodec[] {
  switch (format) {
    case "mkv": return ["auto", "copy", "aac", "opus", "flac", "mp3", "pcm"];
    case "m4a": case "mp4": return ["auto", "copy", "aac"];
    case "opus": case "webm": return ["auto", "copy", "opus"];
    case "wav": return ["auto", "copy", "pcm"];
    case "flac": return ["auto", "copy", "flac"];
    case "mp3": return ["auto", "copy", "mp3"];
    case "original": return ["auto", "copy"];
  }
}

export function FormatControls({ output, onChange, audioOnly = false, expanded = false }: {
  output: Output; onChange: (value: Output) => void; audioOnly?: boolean; expanded?: boolean;
}) {
  const change = (patch: Partial<Output>) => onChange({ ...output, ...patch });
  const isAudio = output.mode === "audio";
  const formats = isAudio ? audioFormats : videoFormats;
  const original = output.format === "original";
  const hasAudio = output.mode !== "video";
  const codec = output.audioCodec;
  const maySetBitrate = !original && codec !== "copy" && (
    ["mp3", "aac", "opus"].includes(codec)
    || (codec === "auto" && ["mp3", "m4a", "opus", "mp4", "mkv", "webm"].includes(output.format))
  );
  const pcm = output.format === "wav" && codec !== "copy" || codec === "pcm";
  const videoCodecs: VideoCodec[] = original ? ["copy"] : output.format === "webm"
    ? ["copy", "vp9", "av1"] : ["copy", "h264", "h265", "vp9", "av1"];
  return <div className="format-controls">
    <div className="segmented" role="group" aria-label="Что скачать">
      {([["audio", "Аудио"], ["both", "Видео + аудио"], ["video", "Видео"]] as const).map(([mode, label]) =>
        <button key={mode} type="button" aria-pressed={output.mode === mode} disabled={audioOnly && mode !== "audio"}
          onClick={() => onChange(changeMode(output, mode))}>{label}</button>)}
    </div>
    <div className="segmented formats" role="group" aria-label="Формат">
      {formats.map(format => <button key={format} type="button" aria-pressed={output.format === format}
        onClick={() => onChange(changeFormat(output, format))}>{formatNames[format]}</button>)}
    </div>
    <div className="control-grid">
      {hasAudio && maySetBitrate && <Field label="Битрейт аудио">
        <Select value={output.bitrate ?? ""} onChange={e => change({ bitrate: e.target.value ? Number(e.target.value) : null })}>
          <option value="">Авто</option>
          {[64, 96, 128, 160, 192, 256, 320].map(rate => <option key={rate} value={rate}>{rate} кбит/с</option>)}
        </Select>
      </Field>}
      {!isAudio && <Field label="Разрешение видео">
        <Select value={output.height ?? ""} onChange={e => change({ height: e.target.value ? Number(e.target.value) : null })}>
          <option value="">Лучшее доступное</option>
          {[2160, 1440, 1080, 720, 480, 360, 240, 144].map(height => <option key={height} value={height}>До {height}p</option>)}
        </Select>
      </Field>}
      {hasAudio && pcm && <Field label="Разрядность PCM">
        <Select value={output.pcmBits} onChange={e => change({ pcmBits: Number(e.target.value) })}>
          {[16, 24, 32].map(bits => <option key={bits} value={bits}>{bits} бит</option>)}
        </Select>
      </Field>}
    </div>
    <Disclosure key={String(expanded)} label="Кодеки и частота" defaultOpen={expanded}>
      <div className="control-grid">
        {hasAudio && <Field label="Аудиокодек">
          <Select value={codec} disabled={original} onChange={e => change({
            audioCodec: e.target.value as AudioCodec, bitrate: null, sampleRate: null,
          })}>
            {audioOptions(output.format).map(option => <option key={option} value={option}>{option === "auto" ? "Авто" : option === "copy" ? "Копировать" : option.toUpperCase()}</option>)}
          </Select>
        </Field>}
        {!isAudio && <Field label="Видеокодек">
          <Select value={output.videoCodec} disabled={original} onChange={e => change({ videoCodec: e.target.value as VideoCodec })}>
            {videoCodecs.map(option => <option key={option} value={option}>{option === "copy" ? "Копировать" : option.toUpperCase()}</option>)}
          </Select>
        </Field>}
        {hasAudio && <Field label="Частота дискретизации">
          <Select value={output.sampleRate ?? ""} disabled={original || codec === "copy"} onChange={e => change({ sampleRate: e.target.value ? Number(e.target.value) : null })}>
            <option value="">Как в источнике</option>
            {[22050, 32000, 44100, 48000, 88200, 96000, 192000].map(rate => <option key={rate} value={rate}>{rate} Гц</option>)}
          </Select>
        </Field>}
      </div>
    </Disclosure>
  </div>;
}

export function Naming({ value, onChange }: { value: string; onChange: (value: string) => void }) {
  const templates = ["{title}", "{artist} — {title}", "{title} — {artist}"];
  return <div className="naming">
    <Field label="Имя файла">
      <Select value={templates.includes(value) ? value : "custom"} onChange={e => onChange(e.target.value === "custom" ? "{title} — {album}" : e.target.value)}>
        <option value={templates[0]}>Название</option>
        <option value={templates[1]}>Исполнитель — Название</option>
        <option value={templates[2]}>Название — Исполнитель</option>
        <option value="custom">Свой шаблон…</option>
      </Select>
    </Field>
    {!templates.includes(value) && <Field label="Свой шаблон · {title}, {artist}, {album}">
      <input value={value} onChange={event => onChange(event.target.value)} />
    </Field>}
  </div>;
}

export function DestinationControls({ output, onChange }: { output: Output; onChange: (value: Output) => void }) {
  const unsupported = ["wav", "opus", "webm"].includes(output.format);
  return <div className="destination-controls">
    <FolderField value={output.destination} onChange={destination => onChange({ ...output, destination })} />
    <Naming value={output.filename} onChange={filename => onChange({ ...output, filename })} />
    <div className="toggle-row">
      <Toggle title="Метаданные" checked={output.metadata} onChange={metadata => onChange({ ...output, metadata })} />
      <Toggle title="Обложка" checked={output.cover && !unsupported} disabled={unsupported} onChange={cover => onChange({ ...output, cover })} />
    </div>
    {unsupported && <p className="subtle">В этот контейнер обложка не встраивается.</p>}
  </div>;
}
