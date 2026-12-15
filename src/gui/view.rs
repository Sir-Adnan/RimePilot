//! Local-only WebView2 host. Commands run on the normal window loop, never in a COM callback.
use super::{wide, PostMessageW, HWND, LPARAM, RECT, WM_APP_UI, WPARAM};
use serde_json::Value;
use std::sync::mpsc::{self, Receiver};
use webview2_com::{
    CoTaskMemPWSTR, CreateCoreWebView2ControllerCompletedHandler, CreateCoreWebView2EnvironmentCompletedHandler, Error,
    Microsoft::Web::WebView2::Win32::{
        CreateCoreWebView2EnvironmentWithOptions, ICoreWebView2, ICoreWebView2Controller, ICoreWebView2Controller4,
        ICoreWebView2Settings3, ICoreWebView2Settings9,
    },
    NavigationStartingEventHandler, NewWindowRequestedEventHandler, Result, WebMessageReceivedEventHandler,
};
use windows::core::{Interface, PCWSTR, PWSTR};
use windows::Win32::UI::WindowsAndMessaging::GetClientRect;

fn document() -> String {
    let mut html = include_str!("../../ui/index.html")
        .replace(
            r#"<link rel="stylesheet" href="font.css">"#,
            concat!("<style>", include_str!("../../ui/font.css"), "</style>"),
        )
        .replace(
            r#"<link rel="stylesheet" href="styles.css">"#,
            concat!("<style>", include_str!("../../ui/styles.css"), "</style>"),
        )
        .replace(r#"<script src="demo.js"></script>"#, "")
        .replace("script-src 'self'", "script-src 'unsafe-inline'")
        .replace("style-src 'self'", "style-src");
    for (name, source) in [
        ("icons", include_str!("../../ui/icons.js")),
        ("effects", include_str!("../../ui/effects.js")),
        ("core", include_str!("../../ui/core.js")),
        ("overview", include_str!("../../ui/overview.js")),
        ("cooling", include_str!("../../ui/cooling.js")),
        ("lighting", include_str!("../../ui/lighting.js")),
        ("charts", include_str!("../../ui/charts.js")),
        ("monitor", include_str!("../../ui/monitor.js")),
        ("compatibility", include_str!("../../ui/compatibility.js")),
        ("desktop", include_str!("../../ui/desktop.js")),
        ("pages", include_str!("../../ui/pages.js")),
        ("app", include_str!("../../ui/app.js")),
    ] {
        html = html.replace(&format!(r#"<script src="{name}.js"></script>"#), &format!("<script>{source}</script>"));
    }
    html
}

pub(super) struct View {
    ctl: ICoreWebView2Controller,
    web: ICoreWebView2,
    pub inbox: Receiver<Value>,
    pub ready: bool,
    pub custom_frame: bool,
    visible: std::cell::Cell<Option<bool>>,
    pub saved: Option<windows::Win32::UI::WindowsAndMessaging::WINDOWPLACEMENT>,
}

impl Drop for View {
    fn drop(&mut self) {
        unsafe {
            let _ = self.ctl.Close();
        }
    }
}

impl View {
    unsafe fn configure(&mut self) -> Result<()> {
        let settings = self.web.Settings()?;
        self.custom_frame =
            settings.cast::<ICoreWebView2Settings9>().and_then(|s| s.SetIsNonClientRegionSupportEnabled(true)).is_ok();
        settings.SetAreDevToolsEnabled(false)?;
        settings.SetAreDefaultContextMenusEnabled(false)?;
        settings.SetAreHostObjectsAllowed(false)?;
        settings.SetIsStatusBarEnabled(false)?;
        settings.SetIsZoomControlEnabled(false)?;
        settings.cast::<ICoreWebView2Settings3>()?.SetAreBrowserAcceleratorKeysEnabled(false)?;
        self.ctl.cast::<ICoreWebView2Controller4>()?.SetAllowExternalDrop(false)?;
        Ok(())
    }
    pub unsafe fn create(hwnd: HWND) -> Result<Self> {
        let base = std::env::var_os("LOCALAPPDATA").ok_or(Error::TaskCanceled)?;
        let folder = std::path::PathBuf::from(base).join(r"RimePilot\WebView2");
        let (tx, rx) = mpsc::channel();
        CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
            Box::new(move |handler| {
                CreateCoreWebView2EnvironmentWithOptions(
                    PCWSTR::null(),
                    &wide(&folder.to_string_lossy()),
                    None,
                    &handler,
                )
                .map_err(Error::WindowsError)
            }),
            Box::new(move |hr, env| {
                hr?;
                let _ = tx.send(env);
                Ok(())
            }),
        )?;
        let env = rx.recv().ok().flatten().ok_or(Error::TaskCanceled)?;
        let (tx, rx) = mpsc::channel();
        CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
            Box::new(move |handler| env.CreateCoreWebView2Controller(hwnd, &handler).map_err(Error::WindowsError)),
            Box::new(move |hr, ctl| {
                hr?;
                let _ = tx.send(ctl);
                Ok(())
            }),
        )?;
        let ctl = rx.recv().ok().flatten().ok_or(Error::TaskCanceled)?;
        let web = ctl.CoreWebView2()?;
        let (tx, inbox) = mpsc::sync_channel(32);
        let mut view = Self {
            ctl,
            web,
            inbox,
            ready: false,
            custom_frame: false,
            visible: std::cell::Cell::new(None),
            saved: None,
        };
        view.configure()?;
        let mut token = 0;
        let mut first = true;
        view.web.add_NavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(move |_, event| {
                if let Some(e) = event {
                    let mut uri = PWSTR::null();
                    e.Uri(&raw mut uri)?;
                    let url = CoTaskMemPWSTR::from(uri).to_string();
                    // NavigateToString gives the initial request a data URI, but the document origin is about:blank.
                    let allowed =
                        first && (url == "about:blank" || url.starts_with("data:text/html;charset=utf-8;base64,"));
                    first = false;
                    e.SetCancel(!allowed)?;
                }
                Ok(())
            })),
            &raw mut token,
        )?;
        view.web.add_NewWindowRequested(
            &NewWindowRequestedEventHandler::create(Box::new(|_, event| {
                if let Some(e) = event {
                    e.SetHandled(true)?;
                }
                Ok(())
            })),
            &raw mut token,
        )?;
        view.web.add_WebMessageReceived(
            &WebMessageReceivedEventHandler::create(Box::new(move |_, event| {
                if let Some(e) = event {
                    let mut origin = PWSTR::null();
                    e.Source(&raw mut origin)?;
                    let source = CoTaskMemPWSTR::from(origin).to_string();
                    if source != "about:blank" {
                        return Ok(());
                    }
                    let mut data = PWSTR::null();
                    e.WebMessageAsJson(&raw mut data)?;
                    let text = CoTaskMemPWSTR::from(data).to_string();
                    if text.len() <= 16384 {
                        if let Ok(value) = serde_json::from_str(&text) {
                            if tx.try_send(value).is_ok() {
                                let _ = PostMessageW(Some(hwnd), WM_APP_UI, WPARAM(0), LPARAM(0));
                            }
                        }
                    }
                }
                Ok(())
            })),
            &raw mut token,
        )?;
        view.resize(hwnd);
        let html = document();
        #[cfg(test)]
        let html=html.replace("<body>",r#"<body><script>window.onerror=(msg,url,line)=>window.chrome.webview.postMessage(["error",msg,line]);</script>"#);
        view.web.NavigateToString(&wide(&html))?;
        Ok(view)
    }

    pub unsafe fn resize(&self, hwnd: HWND) {
        let mut bounds = RECT::default();
        if GetClientRect(hwnd, &raw mut bounds).is_ok() {
            let _ = self.ctl.SetBounds(bounds);
        }
    }
    pub unsafe fn visible(&self, show: bool) {
        if self.visible.replace(Some(show)) == Some(show) {
            return;
        }
        let _ = self.ctl.SetIsVisible(show);
        self.send(&serde_json::json!({"visible":show}));
    }
    pub unsafe fn send(&self, v: &Value) {
        if self.ready {
            let _ = self.web.PostWebMessageAsJson(&wide(&v.to_string()));
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn offline_document() {
        let html = super::document();
        assert!(!html.contains("<script src="));
        assert!(!html.contains("<link rel="));
        assert!(html.contains("default-src 'none'"));
        assert!(html.contains("webview"));
        assert!(!html.contains("function simulate("));
        assert!(html.contains("font/woff2;base64,"));
        assert!(html.len() < 2_000_000);
    }
}
