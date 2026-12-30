//! Explicit, append-only publishing to an existing 260902 Studio library.
use super::*;
fn uuid() -> Result<String> {
    let mut b = [0u8; 16];
    fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut b))
        .map_err(|_| "无法生成工程编号")?;
    b[6] = (b[6] & 15) | 64;
    b[8] = (b[8] & 63) | 128;
    let n = u128::from_be_bytes(b);
    Ok(format!(
        "{:08x}-{:04x}-{:04x}-{:04x}-{:012x}",
        n >> 96,
        (n >> 80) as u16,
        (n >> 64) as u16,
        (n >> 48) as u16,
        n & 0xffffffffffff
    ))
}
fn regular_dir(d: &Path) -> bool {
    fs::symlink_metadata(d).is_ok_and(|m| m.is_dir())
}
impl App {
    fn starter(&self, library: &Path) -> Result<Vec<u8>> {
        for entry in fs::read_dir(library)
            .map_err(|_| "无法打开工程库")?
            .flatten()
        {
            let dir = entry.path();
            if !regular_dir(&dir) {
                continue;
            }
            let Ok(p) = read_json(&dir.join("summary.json")) else {
                continue;
            };
            let meta = &p["project"];
            if meta["sourceTemplateId"] == "260902" && meta["firmwareType"] == "COROS W942" {
                if let Ok(bytes) = bounded(&dir.join("starter.dat"), 32 * MIB) {
                    if !bytes.is_empty() {
                        return Ok(bytes);
                    }
                }
            }
        }
        Err("原工作室没有可用的 NOMAD 260902 模板".into())
    }
    pub(crate) fn publish(&self, v: &Value) -> Result<Value> {
        let mut face = v["project"].clone();
        if self.demo
            || face["sourceTemplateId"] != "260902"
            || face["firmwareType"] != "COROS W942"
            || face["design"]["version"] != 1
            || face["design"]["orbit"].is_object()
        {
            return Err("仅可另存匹配的 NOMAD 260902 工程".into());
        }
        faces::validate(&face)?;
        let preview = faces::png(text(v, "png"))?;
        if preview.len() as u64 > 2 * MIB {
            return Err("预览图过大".into());
        }
        let studio = self.clink.join("studio");
        let library = studio.join("projects");
        if !regular_dir(&self.clink) || !regular_dir(&studio) || !regular_dir(&library) {
            return Err("请先打开 C-LINK 并创建一个 NOMAD 表盘".into());
        }
        let starter = self.starter(&library)?;
        let id = uuid()?;
        face["projectId"] = json!(id);
        face["updatedAt"] = json!(Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true));
        let name = title(v, "name")?;
        face["name"] = json!(name);
        let bytes = serde_json::to_vec(&face).map_err(|_| "无法编码工程")?;
        if bytes.len() as u64 > 32 * MIB {
            return Err("工程文件过大".into());
        }
        let tmp = studio.join(format!(".orbit-{id}"));
        let target = library.join(&id);
        if target.exists() {
            return Err("工程编号冲突".into());
        }
        fs::create_dir(&tmp).map_err(|_| "无法新建工程目录")?;
        let result = (|| {
            write(&tmp.join("starter.dat"), &starter)?;
            write(&tmp.join("preview.png"), &preview)?;
            let file = tmp.join("project.json");
            write(&file, &bytes)?;
            let ts = fs::metadata(&file)
                .and_then(|m| m.modified())
                .map_err(|_| "无法读取工程时间")?
                .duration_since(std::time::UNIX_EPOCH)
                .map_err(|_| "时间无效")?
                .as_secs_f64()
                * 1000.;
            let summary = json!({"size":bytes.len(),"mtimeMs":ts,"project":{"projectId":id,"name":name,"updatedAt":face["updatedAt"],"sourceTemplateId":"260902","firmwareType":"COROS W942"}});
            write(&tmp.join("summary.json"), summary.to_string().as_bytes())?;
            fs::rename(&tmp, &target).map_err(|_| "无法添加工程")?;
            Ok(
                json!({"name":name,"id":format!("studio:{id}"),"source":"studio","updatedAt":face["updatedAt"],"preview":v["png"]}),
            )
        })();
        if result.is_err() {
            let _ = fs::remove_dir_all(tmp);
        }
        result
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn append_only() {
        let mut a = App::local(true);
        a.clink = a.root.join("original");
        a.demo = false;
        let dir = a.clink.join("studio/projects/one");
        let meta = json!({"sourceTemplateId":"260902","firmwareType":"COROS W942"});
        write(
            &dir.join("summary.json"),
            json!({"project":meta}).to_string().as_bytes(),
        )
        .unwrap();
        write(&dir.join("starter.dat"), b"sample").unwrap();
        let mut p = meta.clone();
        p["name"] = json!("source");
        p["design"] = json!({"version":1,"artwork":{}});
        let png="data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+aZ4YAAAAASUVORK5CYII=";
        let req = json!({"project":p,"png":png,"name":"new"});
        let row = a.publish(&req).unwrap();
        assert_eq!(a.face(text(&row, "id")).unwrap()["name"], "new");
        assert_ne!(a.publish(&req).unwrap()["id"], row["id"]);
        assert_eq!(fs::read(dir.join("starter.dat")).unwrap(), b"sample");
        assert_eq!(
            fs::read_dir(a.clink.join("studio/projects"))
                .unwrap()
                .count(),
            3
        );
        let _ = fs::remove_dir_all(a.root);
    }
}
