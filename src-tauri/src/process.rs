use anyhow::{Context, Result, bail, ensure};
use std::{
    io::{BufRead, BufReader, Read},
    path::Path,
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Duration,
};

pub fn capture(exe: &Path, args: &[String], cwd: &Path, cancel: &AtomicBool) -> Result<String> {
    let mut result = String::new();
    let mut limit = false;
    stream(exe, args, cwd, cancel, |line, is_error| {
        if !is_error && result.len() + line.len() < 32 * 1024 * 1024 {
            result.push_str(line);
            result.push('\n');
        } else if !is_error {
            limit = true;
        }
    })?;
    ensure!(!limit, "Ответ движка превышает 32 МиБ.");
    Ok(result)
}

pub fn stream(
    exe: &Path,
    args: &[String],
    cwd: &Path,
    cancel: &AtomicBool,
    mut receive: impl FnMut(&str, bool),
) -> Result<()> {
    ensure!(!cancel.load(Ordering::Acquire), "Операция отменена.");
    let mut command = Command::new(exe);
    command
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = command
        .spawn()
        .with_context(|| format!("Не удалось запустить {}", exe.display()))?;
    let job = match ProcessGroup::attach(&child) {
        Ok(job) => job,
        Err(error) => {
            let _ = child.kill();
            let _ = child.wait();
            return Err(error).context("Не удалось изолировать дочерние процессы");
        }
    };
    let stdout = child
        .stdout
        .take()
        .context("Нет stdout дочернего процесса")?;
    let stderr = child
        .stderr
        .take()
        .context("Нет stderr дочернего процесса")?;
    let (send, read) = mpsc::sync_channel(32);
    let out = reader(stdout, false, send.clone());
    let err = reader(stderr, true, send);
    let mut last_error = String::new();
    let mut group = Some(job);
    let mut status = None;
    let mut cancelled = false;
    loop {
        match read.recv_timeout(Duration::from_millis(75)) {
            Ok((line, is_error)) => {
                if is_error && !line.trim().is_empty() {
                    last_error = line.chars().take(2000).collect();
                }
                receive(&line, is_error);
            }
            Err(mpsc::RecvTimeoutError::Disconnected) if status.is_some() => break,
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                std::thread::sleep(Duration::from_millis(30))
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
        if status.is_none() {
            if cancel.load(Ordering::Acquire) {
                cancelled = true;
                drop(group.take());
                let _ = child.kill();
                status = Some(child.wait()?);
            } else if let Some(result) = child.try_wait()? {
                status = Some(result);
                drop(group.take());
            }
        }
    }
    out.join()
        .map_err(|_| anyhow::anyhow!("Поток stdout завершился аварийно"))??;
    err.join()
        .map_err(|_| anyhow::anyhow!("Поток stderr завершился аварийно"))??;
    if cancelled {
        bail!("Операция отменена.");
    }
    let status = status.context("Движок не вернул код завершения")?;
    ensure!(
        status.success(),
        "{}: {}. {}",
        exe.file_name().unwrap_or_default().to_string_lossy(),
        status,
        last_error
    );
    Ok(())
}

fn reader(
    stream: impl Read + Send + 'static,
    is_error: bool,
    send: mpsc::SyncSender<(String, bool)>,
) -> std::thread::JoinHandle<std::io::Result<()>> {
    std::thread::spawn(move || {
        let mut reader = BufReader::new(stream);
        let mut buffer = Vec::new();
        while reader
            .by_ref()
            .take(32 * 1024 * 1024)
            .read_until(b'\n', &mut buffer)?
            > 0
        {
            let line = String::from_utf8_lossy(&buffer)
                .trim_end_matches(['\r', '\n'])
                .to_string();
            if send.send((line, is_error)).is_err() {
                break;
            }
            buffer.clear();
        }
        Ok(())
    })
}

#[cfg(windows)]
struct ProcessGroup(windows_sys::Win32::Foundation::HANDLE);

#[cfg(windows)]
impl ProcessGroup {
    fn attach(child: &Child) -> Result<Self> {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::System::JobObjects::*;
        let handle = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        if handle.is_null() {
            return Err(std::io::Error::last_os_error().into());
        }
        let group = Self(handle);
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        if unsafe {
            SetInformationJobObject(
                handle,
                JobObjectExtendedLimitInformation,
                (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            )
        } == 0
            || unsafe { AssignProcessToJobObject(handle, child.as_raw_handle()) } == 0
        {
            return Err(std::io::Error::last_os_error().into());
        }
        Ok(group)
    }
}

#[cfg(windows)]
impl Drop for ProcessGroup {
    fn drop(&mut self) {
        unsafe { windows_sys::Win32::Foundation::CloseHandle(self.0) };
    }
}

#[cfg(not(windows))]
struct ProcessGroup;
#[cfg(not(windows))]
impl ProcessGroup {
    fn attach(_: &Child) -> Result<Self> {
        Ok(Self)
    }
}
