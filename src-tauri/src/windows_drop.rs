use crate::queue::Queue;
use std::{path::PathBuf, sync::Arc};
use tauri::{Emitter, Manager, WebviewWindow};
use webview2_com::{
    CoTaskMemPWSTR,
    Microsoft::Web::WebView2::Win32::{
        ICoreWebView2Controller, ICoreWebView2File, ICoreWebView2WebMessageReceivedEventArgs,
        ICoreWebView2WebMessageReceivedEventArgs2,
    },
    WebMessageReceivedEventHandler,
};
use windows_core::{Interface, PWSTR};

const DROP_MESSAGE: &str = "media-downloader.drop.files";

pub fn install(window: &WebviewWindow) -> tauri::Result<()> {
    let target = window.clone();
    window.with_webview(move |platform| {
        if let Err(error) = register(platform.controller(), target.clone()) {
            target
                .state::<Arc<Queue>>()
                .log(format!("Перетаскивание файлов: {error:#}"));
        }
    })
}

fn register(
    controller: ICoreWebView2Controller,
    target: WebviewWindow,
) -> windows_core::Result<()> {
    let handler = WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
        if let Some(args) = args
            && is_drop_message(&args)?
        {
            match file_paths(&args) {
                Ok(paths) => {
                    if let Err(error) = target.emit("media-file-drop", paths) {
                        target
                            .state::<Arc<Queue>>()
                            .log(format!("Перетаскивание файлов: {error}"));
                    }
                }
                Err(error) => {
                    target
                        .state::<Arc<Queue>>()
                        .log(format!("WebView2 не передал файл: {error}"));
                    let _ = target.emit("media-file-drop", Vec::<PathBuf>::new());
                }
            }
        }
        Ok(())
    }));
    let mut token = 0;
    unsafe {
        controller
            .CoreWebView2()?
            .add_WebMessageReceived(&handler, &mut token)
    }
}

fn is_drop_message(args: &ICoreWebView2WebMessageReceivedEventArgs) -> windows_core::Result<bool> {
    let mut message = PWSTR::null();
    if unsafe { args.TryGetWebMessageAsString(&mut message) }.is_err()
        || CoTaskMemPWSTR::from(message).to_string() != DROP_MESSAGE
    {
        return Ok(false);
    }
    let mut origin = PWSTR::null();
    unsafe { args.Source(&mut origin)? };
    let origin = CoTaskMemPWSTR::from(origin).to_string();
    Ok(origin.starts_with("http://tauri.localhost/")
        || origin.starts_with("https://tauri.localhost/")
        || cfg!(debug_assertions) && origin.starts_with("http://127.0.0.1:1420/"))
}

fn file_paths(
    args: &ICoreWebView2WebMessageReceivedEventArgs,
) -> windows_core::Result<Vec<PathBuf>> {
    let args: ICoreWebView2WebMessageReceivedEventArgs2 = args.cast()?;
    let collection = unsafe { args.AdditionalObjects()? };
    let mut count = 0;
    unsafe { collection.Count(&mut count)? };
    let mut paths = Vec::new();
    for index in 0..count.min(1000) {
        let object = unsafe { collection.GetValueAtIndex(index)? };
        let file = object.cast::<ICoreWebView2File>()?;
        let mut path = PWSTR::null();
        unsafe { file.Path(&mut path)? };
        let path = PathBuf::from(CoTaskMemPWSTR::from(path).to_string());
        if path.is_absolute() {
            paths.push(path);
        }
    }
    Ok(paths)
}
