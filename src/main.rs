use orbitdesk::App;
use serde_json::json;

#[cfg(target_os = "macos")]
mod mac {
    use super::*;
    use serde_json::Value;
    use std::{
        ffi::{c_char, CStr, CString},
        path::Path,
        sync::{Mutex, OnceLock},
    };

    static APP: OnceLock<App> = OnceLock::new();
    extern "C" {
        fn orbit_window(page: *const c_char, smoke: i32, demo: i32) -> i32;
    }

    #[no_mangle]
    unsafe extern "C" fn orbit_ble_step(input: *const c_char) -> *mut c_char {
        static SESSION: OnceLock<Mutex<orbitdesk::bluetooth::Session>> = OnceLock::new();
        let response = std::panic::catch_unwind(|| {
            let event: Value = serde_json::from_slice(CStr::from_ptr(input).to_bytes()).ok()?;
            let mut session = SESSION.get_or_init(Mutex::default).lock().ok()?;
            Some(session.event(&event))
        })
        .ok()
        .flatten()
        .unwrap_or_else(|| json!({"code":10002,"msg":"无法处理蓝牙事件","data":null}));
        CString::new(response.to_string()).unwrap().into_raw()
    }

    #[no_mangle]
    unsafe extern "C" fn orbit_request(input: *const c_char, path: *const c_char) -> *mut c_char {
        let result = std::panic::catch_unwind(|| {
            let raw = CStr::from_ptr(input).to_bytes();
            if raw.len() > 48 * 1024 * 1024 {
                return Err("请求过大".to_owned());
            }
            let q: Value = serde_json::from_slice(raw).map_err(|_| "无法读取请求")?;
            let chosen = if path.is_null() {
                None
            } else {
                Some(Path::new(
                    CStr::from_ptr(path).to_str().map_err(|_| "路径不可用")?,
                ))
            };
            APP.get()
                .ok_or("未初始化")?
                .run(orbitdesk::text(&q, "op"), &q["request"], chosen)
        })
        .unwrap_or_else(|_| Err("无法处理该工程".into()));
        let v = match result {
            Ok(data) => json!({"code":200,"msg":"成功","data":data}),
            Err(e) => json!({"code":10001,"msg":e,"data":null}),
        };
        CString::new(v.to_string()).unwrap().into_raw()
    }
    #[no_mangle]
    unsafe extern "C" fn orbit_free(out: *mut c_char) {
        drop(CString::from_raw(out))
    }
    pub fn launch(a: App, smoke: bool, showcase: bool) {
        let demo = i32::from(a.demo);
        let _ = APP.set(a);
        let initial = if std::env::args().any(|arg| arg == "--watch") {
            "gear"
        } else {
            "home"
        };
        let html = include_str!("../ui/index.html")
            .replace("INITIAL_VIEW", initial)
            .replace("/*STYLE*/", include_str!("../ui/main.css"))
            .replace(
                "/*LOGIC*/",
                &[
                    include_str!("../ui/app.js"),
                    include_str!("../ui/dial.js"),
                    include_str!("../ui/studio.js"),
                    include_str!("../ui/bluetooth.js"),
                    include_str!("../ui/start.js"),
                ]
                .join("\n"),
            );
        let page = CString::new(html).expect("embedded page");
        let status = unsafe {
            orbit_window(
                page.as_ptr(),
                if showcase { 2 } else { i32::from(smoke) },
                demo,
            )
        };
        if smoke && APP.get().is_some_and(|a| a.demo) {
            let _ = std::fs::remove_dir_all(&APP.get().unwrap().root);
        }
        std::process::exit(status)
    }
}
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let flag = |s: &str| args.iter().any(|arg| arg == s);
    let app = App::local(flag("--demo") || flag("--showcase"));
    if flag("--mcp") {
        orbitdesk::mcp::serve(&app);
        return;
    }
    if flag("--check") {
        let check = || -> orbitdesk::Result<()> {
            let feed = app.snapshot()?;
            let rows = app.list_faces()?;
            let mut valid = 0;
            let mut animated = 0;
            for row in &rows {
                let p = app.face(orbitdesk::text(row, "id"))?;
                if orbitdesk::faces::validate(&p).is_ok() {
                    valid += 1;
                }
                if p["design"]["animation"]["enabled"] == true {
                    animated += 1;
                }
            }
            println!(
                "{}",
                json!({"projects":rows.len(),"valid":valid,"animated":animated,"dataSource":feed["source"],"skipped":feed["skipped"]})
            );
            Ok(())
        };
        if let Err(e) = check() {
            eprintln!("{e}");
            std::process::exit(1)
        }
        return;
    }
    #[cfg(target_os = "macos")]
    mac::launch(
        app,
        flag("--ui-test") || flag("--showcase"),
        flag("--showcase"),
    );
    #[cfg(not(target_os = "macos"))]
    eprintln!("The desktop window requires macOS. Try --check or --mcp.");
}
