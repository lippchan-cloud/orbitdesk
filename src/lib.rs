//! OrbitDesk's local command boundary. No HTTP server, cloud API or credential store.
pub mod bluetooth;
mod bridge;
pub mod data;
pub mod faces;
mod files;
pub mod mcp;
use chrono::{Local, Utc};
use serde_json::{json, Value};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

pub type Result<T> = std::result::Result<T, String>;
const MIB: u64 = 1024 * 1024;

#[derive(Clone)]
pub struct App {
    pub clink: PathBuf,
    pub root: PathBuf,
    pub demo: bool,
}
pub fn new_id() -> String {
    static COUNT: AtomicU64 = AtomicU64::new(0);
    format!(
        "{:x}-{:x}-{:x}",
        Utc::now().timestamp_nanos_opt().unwrap_or(0),
        std::process::id(),
        COUNT.fetch_add(1, Ordering::Relaxed)
    )
}
pub fn safe_id(id: &str) -> Result<&str> {
    if id.is_empty()
        || id.len() > 128
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        Err("无效的记录编号".into())
    } else {
        Ok(id)
    }
}
pub fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or("").trim()
}
pub fn title(v: &Value, key: &str) -> Result<String> {
    let s = text(v, key);
    if s.is_empty() || s.chars().count() > 90 || s.chars().any(char::is_control) {
        return Err("请输入 1 到 90 个字符的名称".into());
    }
    Ok(s.to_owned())
}
pub fn bounded(p: &Path, limit: u64) -> Result<Vec<u8>> {
    let meta = fs::symlink_metadata(p).map_err(|_| "找不到文件")?;
    if !meta.is_file() || meta.len() > limit {
        return Err("文件过大，或不是普通文件".into());
    }
    let mut bytes = Vec::new();
    fs::File::open(p)
        .and_then(|f| f.take(limit + 1).read_to_end(&mut bytes))
        .map_err(|_| "无法读取文件")?;
    if bytes.len() as u64 > limit {
        return Err("文件过大".into());
    }
    Ok(bytes)
}
pub fn read_json(p: &Path) -> Result<Value> {
    serde_json::from_slice(&bounded(p, 32 * MIB)?).map_err(|_| "无法解析 JSON 文件".into())
}
pub fn write(p: &Path, bytes: &[u8]) -> Result<()> {
    let folder = p.parent().ok_or("路径无效")?;
    fs::create_dir_all(folder).map_err(|_| "不能创建目录")?;
    let tmp = folder.join(format!(".{}.tmp", new_id()));
    let result = (|| {
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut f = options.open(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        fs::rename(&tmp, p)
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result.map_err(|_| "写入失败，请检查磁盘空间和目录权限".into())
}
pub fn date(s: &str) -> Result<chrono::NaiveDate> {
    chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|_| "日期无效".to_owned())
}
impl App {
    pub fn local(demo: bool) -> Self {
        let base = PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
            .join("Library/Application Support");
        Self {
            clink: base.join("C-LINK"),
            root: if demo {
                std::env::temp_dir().join(format!("orbit-demo-{}", new_id()))
            } else {
                base.join("OrbitDesk")
            },
            demo,
        }
    }
    fn state(&self) -> Result<Value> {
        let file = self.root.join("journal.json");
        if !file.exists() {
            return Ok(json!({"plans":[],"favorites":[],"goal":30,"routes":[],"notes":{}}));
        }
        let v = read_json(&file)?;
        if !v["plans"].is_array()
            || !v["favorites"].is_array()
            || !v["routes"].is_array()
            || !v["notes"].is_object()
        {
            return Err("本地记录格式有误，原文件已保留".into());
        }
        Ok(v)
    }
    fn modify(&self, op: &str, v: &Value) -> Result<Value> {
        let mut db = self.state()?;
        match op {
            "plan.save" => {
                let name = title(v, "name")?;
                let d = date(text(v, "day"))?;
                let mins = v["minutes"]
                    .as_u64()
                    .filter(|n| (1..=1440).contains(n))
                    .ok_or("训练时长须在 1 到 1440 分钟之间")?;
                let mut id = text(v, "id").to_owned();
                let rows = db["plans"].as_array_mut().unwrap();
                let i = if id.is_empty() {
                    id = new_id();
                    rows.push(Value::Null);
                    rows.len() - 1
                } else {
                    rows.iter()
                        .position(|p| p["id"] == id)
                        .ok_or("计划不存在")?
                };
                let note = text(v, "note");
                if note.chars().count() > 2000 {
                    return Err("训练说明太长".into());
                }
                let done = rows[i]["done"].as_bool().unwrap_or(false);
                rows[i] = json!({"id":id,"name":name,"day":d.to_string(),"minutes":mins,"note":note,"done":done});
            }
            "plan.toggle" | "plan.delete" => {
                let rows = db["plans"].as_array_mut().unwrap();
                let i = rows
                    .iter()
                    .position(|p| p["id"] == text(v, "id"))
                    .ok_or("找不到计划")?;
                if op == "plan.delete" {
                    rows.remove(i);
                } else {
                    rows[i]["done"] = json!(rows[i]["done"] != true);
                }
            }
            "favorite" => {
                let id = safe_id(text(v, "id"))?;
                let a = db["favorites"].as_array_mut().unwrap();
                if a.iter().any(|x| x == id) {
                    a.retain(|x| x != id);
                } else {
                    a.push(json!(id))
                }
            }
            "note" => {
                let id = text(v, "id");
                let note = text(v, "note");
                if id.is_empty() || id.len() > 200 || note.chars().count() > 2000 {
                    return Err("无效的活动笔记".into());
                }
                db["notes"][id] = json!(note);
            }
            "goal" => {
                db["goal"] = json!(v["value"]
                    .as_u64()
                    .filter(|n| (1..=2000).contains(n))
                    .ok_or("周目标应在 1 到 2000 公里之间")?)
            }
            _ => return Err("无效操作".into()),
        }
        self.persist(&db)?;
        Ok(db)
    }
    fn persist(&self, db: &Value) -> Result<()> {
        let bytes = serde_json::to_vec(db).map_err(|_| "无法编码本地记录")?;
        if bytes.len() > 16 * 1024 * 1024 {
            return Err("本地记录已达上限".into());
        }
        write(&self.root.join("journal.json"), &bytes)
    }
    pub fn run(&self, op: &str, v: &Value, selected: Option<&Path>) -> Result<Value> {
        let file = || -> Result<&Path> {
            let path = selected.ok_or_else(|| "请选择本地文件".to_owned())?;
            if matches!(
                op,
                "face.png" | "face.export" | "route.export" | "activities.csv" | "media.copy"
            ) {
                let parent = if op == "media.copy" {
                    path
                } else {
                    path.parent().ok_or("无效路径")?
                };
                let folder = fs::canonicalize(parent).map_err(|_| "无法读取目标文件夹")?;
                for blocked in [&self.clink, &self.root] {
                    if fs::canonicalize(blocked).is_ok_and(|p| folder.starts_with(p)) {
                        return Err("请选择应用数据目录之外的位置".into());
                    }
                }
            }
            Ok(path)
        };
        match op {
            "home" => {
                let mut state = self.state()?;
                let feed = self.snapshot()?;
                state["feed"] = feed;
                state["faces"] = json!(self.list_faces()?);
                state["today"] = json!(Local::now().format("%Y-%m-%d").to_string());
                state["demo"] = json!(self.demo);
                Ok(state)
            }
            "activity" => self.detail(text(v, "id")),
            "face.get" => self.face(text(v, "id")),
            "face.save" => self.save_face(v),
            "face.publish" => self.publish(v),
            "face.import" => self.import_face(file()?),
            "face.export" => self.export_face(v, file()?),
            "face.png" => {
                write(file()?, &faces::png(text(v, "png"))?)?;
                Ok(json!(true))
            }
            "route.import" => self.import_route(file()?),
            "route.get" => self.route(text(v, "id")),
            "route.export" => self.export_route(v, file()?),
            "activities.csv" => self.export_csv(file()?),
            "media.scan" => files::scan(file()?),
            "media.copy" => files::transfer(v, file()?),
            _ => self.modify(op, v),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dates_and_ids() {
        assert!(safe_id("../../outside").is_err());
        assert!(safe_id("face-20").is_ok());
        assert!(date("2026-02-29").is_err());
    }
    #[test]
    fn plans_roundtrip() {
        let a = App::local(true);
        assert!(a
            .run(
                "plan.save",
                &json!({"name":"晨跑","day":"2026-01-01","minutes":0}),
                None
            )
            .is_err());
        let s = a
            .run(
                "plan.save",
                &json!({"name":"晨跑","day":"2026-01-01","minutes":30}),
                None,
            )
            .unwrap();
        let id = s["plans"][0]["id"].clone();
        assert_eq!(
            a.run("plan.toggle", &json!({"id":id}), None).unwrap()["plans"][0]["done"],
            true
        );
        assert_eq!(a.state().unwrap()["plans"][0]["minutes"], 30);
        assert_eq!(
            a.run("plan.delete", &json!({"id":id}), None).unwrap()["plans"],
            json!([])
        );
        let _ = fs::remove_dir_all(a.root);
    }
}
