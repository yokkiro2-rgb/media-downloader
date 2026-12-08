use crate::model::Metadata;
use anyhow::{Context, Result, bail, ensure};
use std::{
    io,
    path::{Path, PathBuf},
};

pub fn validate_template(template: &str) -> Result<()> {
    ensure!(
        !template.trim().is_empty() && template.chars().count() <= 150,
        "Шаблон должен содержать от 1 до 150 символов."
    );
    let remaining = template
        .replace("{title}", "")
        .replace("{artist}", "")
        .replace("{album}", "");
    ensure!(
        !remaining.contains(['{', '}']),
        "В шаблоне допустимы только {{title}}, {{artist}}, {{album}}."
    );
    Ok(())
}

pub fn render_name(template: &str, tags: &Metadata) -> String {
    let expanded = match (template, tags.artist.trim().is_empty()) {
        ("{artist} — {title}" | "{title} — {artist}", true) => tags.title.clone(),
        _ => {
            let mut expanded = String::new();
            let mut rest = template;
            while let Some(open) = rest.find('{') {
                expanded.push_str(&rest[..open]);
                let Some(close) = rest[open..].find('}') else {
                    break;
                };
                let end = open + close;
                expanded.push_str(match &rest[open + 1..end] {
                    "title" => &tags.title,
                    "artist" => &tags.artist,
                    "album" => &tags.album,
                    _ => "",
                });
                rest = &rest[end + 1..];
            }
            expanded.push_str(rest);
            expanded
        }
    };
    safe_name(&expanded)
}

fn safe_name(value: &str) -> String {
    let mut name = String::new();
    let mut utf16 = 0;
    for ch in value.trim().chars() {
        utf16 += ch.len_utf16();
        if utf16 > 160 {
            break;
        }
        name.push(if ch.is_control() || "<>:\"/\\|?*".contains(ch) {
            '_'
        } else {
            ch
        });
    }
    let name = name.trim_end_matches([' ', '.']);
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    if name.is_empty() {
        return "Без названия".into();
    }
    if matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || stem
        .strip_prefix("COM")
        .or_else(|| stem.strip_prefix("LPT"))
        .is_some_and(|s| {
            matches!(
                s,
                "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
        })
    {
        return format!("_{name}");
    }
    name.into()
}

pub fn publish(
    source: &Path,
    destination: &Path,
    name: &str,
    ext: &str,
    mut prepare: impl FnMut(&Path) -> Result<()>,
) -> Result<PathBuf> {
    for index in 1..=10_000 {
        let filename = if index == 1 {
            format!("{name}.{ext}")
        } else {
            format!("{name} ({index}).{ext}")
        };
        let target = destination.join(filename);
        if target.exists() {
            continue;
        }
        prepare(&target)?;
        match move_without_replacing(source, &target) {
            Ok(()) => return Ok(target),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists || target.exists() => {
                continue;
            }
            Err(error) => {
                return Err(error)
                    .with_context(|| format!("Не удалось сохранить {}", target.display()));
            }
        }
    }
    bail!("Слишком много одноимённых файлов в выбранной папке.")
}

#[cfg(windows)]
fn move_without_replacing(source: &Path, destination: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::MoveFileW;
    let wide = |path: &Path| {
        path.as_os_str()
            .encode_wide()
            .chain([0])
            .collect::<Vec<_>>()
    };
    let from = wide(&source.canonicalize()?);
    let target_dir = destination
        .parent()
        .ok_or_else(|| io::Error::other("missing parent"))?
        .canonicalize()?;
    let to = wide(
        &target_dir.join(
            destination
                .file_name()
                .ok_or_else(|| io::Error::other("missing file name"))?,
        ),
    );
    if unsafe { MoveFileW(from.as_ptr(), to.as_ptr()) } == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

#[cfg(not(windows))]
fn move_without_replacing(source: &Path, destination: &Path) -> io::Result<()> {
    std::fs::hard_link(source, destination)?;
    std::fs::remove_file(source)
}

pub fn append_tags(args: &mut Vec<String>, tags: &Metadata, ext: &str) {
    for (field, value) in [
        ("title", &tags.title),
        ("artist", &tags.artist),
        ("album", &tags.album),
        ("date", &tags.date),
    ] {
        if !value.is_empty() {
            args.extend(["-metadata".into(), format!("{field}={value}")]);
        }
    }
    if !tags.source_url.is_empty() {
        args.extend(["-metadata".into(), format!("comment={}", tags.source_url)]);
        if ext == "mp3" {
            args.extend(["-metadata".into(), format!("WOAS={}", tags.source_url)]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filenames_preserve_unicode_and_do_not_inject_template_fields() {
        let tags = Metadata {
            title: "с тобою {artist}: живьём?".into(),
            artist: "ёлка".into(),
            ..Metadata::default()
        };
        assert_eq!(render_name("{title}", &tags), "с тобою {artist}_ живьём_");
        assert_eq!(
            render_name("{artist} — {title}", &tags),
            "ёлка — с тобою {artist}_ живьём_"
        );
        assert_eq!(safe_name("COM¹.mp3"), "_COM¹.mp3");
        assert_eq!(safe_name(" NUL. "), "_NUL");
        assert_eq!(
            safe_name("😀".repeat(90).as_str()).encode_utf16().count(),
            160
        );
        assert!(validate_template("{unknown}").is_err());
    }
}
