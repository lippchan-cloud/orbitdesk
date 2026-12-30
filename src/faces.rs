use super::*;
use base64::{engine::general_purpose::STANDARD, Engine};
pub fn png(url: &str) -> Result<Vec<u8>> {
    let data = url
        .strip_prefix("data:image/png;base64,")
        .filter(|s| s.len() < 12 * 1024 * 1024)
        .ok_or("请使用 PNG 图片")?;
    let b = STANDARD.decode(data).map_err(|_| "损坏的图片")?;
    if b.len() < 24 || !b.starts_with(b"\x89PNG\r\n\x1a\n") || &b[12..16] != b"IHDR" {
        return Err("无效的 PNG 文件".into());
    }
    for offset in [16, 20] {
        let dim = u32::from_be_bytes(b[offset..offset + 4].try_into().unwrap());
        if !(1..=4096).contains(&dim) {
            return Err("图片尺寸超出范围".into());
        }
    }
    Ok(b)
}
fn preview(dir: &Path) -> String {
    let path = dir.join("preview.png");
    match bounded(&path, 2 * MIB) {
        Ok(bytes) if bytes.starts_with(b"\x89PNG\r\n\x1a\n") => {
            format!("data:image/png;base64,{}", STANDARD.encode(bytes))
        }
        _ => String::new(),
    }
}
fn supported(p: &Value) -> bool {
    p["sourceTemplateId"] == "260902" || p["sourceTemplateId"] == "orbit-v1"
}
pub fn validate(p: &Value) -> Result<()> {
    title(p, "name")?;
    if !supported(p) {
        return Err("仅支持 NOMAD 260902 或 OrbitDesk 工程".into());
    }
    let d = &p["design"];
    if !d.is_object() || (!d["artwork"].is_object() && !d["orbit"].is_object()) {
        return Err("工程缺少可用的画布".into());
    }
    if let Some(anim) = d["animation"]["frames"].as_array() {
        if anim.len() > 120 {
            return Err("超过 120 帧".into());
        }
        if d["animation"]["enabled"] == true {
            if anim.is_empty()
                || d["animation"]["delays"].as_array().map(Vec::len) != Some(anim.len())
            {
                return Err("帧与时长不匹配".into());
            }
            for f in anim {
                png(f.as_str().unwrap_or_default())?;
            }
        }
    }
    Ok(())
}
fn fresh(n: usize) -> Value {
    let (title, accent, pattern) = match n {
        1 => ("潮汐线", "#60def4", "tide"),
        2 => ("日落山径", "#ff8855", "ridge"),
        _ => ("极昼轨道", "#ccfc4e", "orbit"),
    };
    json!({"projectId":format!("preset-{n}"),"name":title,"sourceTemplateId":"orbit-v1","firmwareType":"NOMAD","design":{"version":1,"orbit":{"pattern":pattern},"accentColor":accent,"addSeconds":true,"layerVisibility":{"hours":true,"minutes":true,"seconds":true,"heartRate":true,"dateMonth":true,"dateDay":true,"weather":true,"batteryIcon":true},"layoutOffsets":{}}})
}
impl App {
    fn original(&self) -> PathBuf {
        self.clink.join("studio/projects")
    }
    fn drafts(&self) -> PathBuf {
        self.root.join("faces")
    }
    fn dir(&self, id: &str) -> Result<PathBuf> {
        let (library, key) = id.split_once(':').ok_or("工程编号无效")?;
        let base = match library {
            "local" => self.drafts(),
            "studio" if !self.demo => self.original(),
            _ => return Err("未知工程来源".into()),
        };
        let dir = base.join(safe_id(key)?);
        if !fs::symlink_metadata(&dir)
            .map(|m| m.is_dir())
            .unwrap_or(false)
        {
            return Err("工程目录不可用".into());
        }
        Ok(dir)
    }
    pub fn list_faces(&self) -> Result<Vec<Value>> {
        let mut list = Vec::new();
        for (source, base) in [("local", self.drafts()), ("studio", self.original())] {
            if self.demo && source == "studio" {
                continue;
            }
            if !base.exists() {
                continue;
            }
            let mut rows = Vec::new();
            for e in fs::read_dir(&base)
                .map_err(|_| "无法读取工作室目录")?
                .flatten()
            {
                let Some(key) = e.file_name().to_str().map(str::to_owned) else {
                    continue;
                };
                if safe_id(&key).is_err() || !e.file_type().is_ok_and(|t| t.is_dir()) {
                    continue;
                }
                let dir = e.path();
                let summary = read_json(&dir.join("summary.json")).ok();
                let match_meta = summary
                    .as_ref()
                    .filter(|s| s["project"]["name"].is_string());
                let meta = if let Some(s) = match_meta {
                    &s["project"]
                } else {
                    let Ok(full) = read_json(&dir.join("project.json")) else {
                        continue;
                    };
                    rows.push(json!({"id":format!("{source}:{key}"),"name":full["name"],"updatedAt":full["updatedAt"],"source":source,"preview":preview(&dir)}));
                    continue;
                };
                rows.push(json!({"id":format!("{source}:{key}"),"name":meta["name"],"updatedAt":meta["updatedAt"],"source":source,"preview":preview(&dir)}));
            }
            rows.sort_by(|a, b| text(b, "updatedAt").cmp(text(a, "updatedAt")));
            list.extend(rows);
        }
        for i in 0..3 {
            let p = fresh(i);
            list.push(
                json!({"id":format!("preset:{i}"),"name":p["name"],"source":"preset","preview":""}),
            );
        }
        Ok(list)
    }
    pub fn face(&self, id: &str) -> Result<Value> {
        if let Some(k) = id.strip_prefix("preset:") {
            let n = k
                .parse::<usize>()
                .ok()
                .filter(|v| *v < 3)
                .ok_or("模板无效")?;
            return Ok(fresh(n));
        }
        let d = read_json(&self.dir(id)?.join("project.json"))?;
        if !d["design"].is_object() {
            return Err("缺少表盘设计".into());
        }
        Ok(d)
    }
    pub(crate) fn import_face(&self, p: &Path) -> Result<Value> {
        let v = read_json(p)?;
        validate(&v)?;
        Ok(v)
    }
    pub fn save_face(&self, v: &Value) -> Result<Value> {
        let mut p = v["project"].clone();
        validate(&p)?;
        let key = new_id();
        p["projectId"] = json!(key);
        p["updatedAt"] = json!(Utc::now().to_rfc3339());
        let data = serde_json::to_vec(&p).map_err(|_| "无法写入工程")?;
        if data.len() as u64 > 32 * MIB {
            return Err("工程超过 32 MiB".into());
        }
        let dir = self.drafts().join(&key);
        let tmp = self.drafts().join(format!(".{key}"));
        fs::create_dir_all(&tmp).map_err(|_| "无法创建草稿目录")?;
        let result = (|| {
            let raw = text(v, "png");
            if !raw.is_empty() {
                let b = png(raw)?;
                if b.len() as u64 > 2 * MIB {
                    return Err("缩略图太大".into());
                }
                write(&tmp.join("preview.png"), &b)?
            }
            write(&tmp.join("project.json"), &data)?;
            fs::rename(&tmp, &dir).map_err(|_| "无法保存草稿".to_owned())?;
            Ok(
                json!({"id":format!("local:{key}"),"name":p["name"],"preview":preview(&dir),"source":"local","updatedAt":p["updatedAt"]}),
            )
        })();
        if result.is_err() {
            let _ = fs::remove_dir_all(&tmp);
        }
        result
    }
    pub(crate) fn export_face(&self, v: &Value, p: &Path) -> Result<Value> {
        let face = &v["project"];
        validate(face)?;
        let bytes = serde_json::to_vec(face).map_err(|_| "无法导出表盘")?;
        if bytes.len() as u64 > 32 * MIB {
            return Err("工程超过 32 MiB".into());
        }
        write(p, &bytes)?;
        Ok(json!(true))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn face_copy() {
        let app = App::local(true);
        let f = app.face("preset:0").unwrap();
        let row = app.save_face(&json!({"project":f})).unwrap();
        assert_eq!(app.face(text(&row, "id")).unwrap()["design"], f["design"]);
        assert!(app.face("local:../data").is_err());
        assert!(app.face("studio:origin").is_err());
        assert_eq!(app.list_faces().unwrap().len(), 4);
        let _ = fs::remove_dir_all(app.root);
    }
    #[test]
    fn invalid_images() {
        assert!(png("data:image/png;base64,AAA=").is_err());
    }
}
