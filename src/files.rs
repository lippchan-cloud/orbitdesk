use super::*;
use quick_xml::{events::Event, Reader};
use std::{
    collections::HashMap,
    sync::{Mutex, OnceLock},
};

fn length_m(points: &[[f64; 2]]) -> f64 {
    points
        .windows(2)
        .map(|w| {
            let [x, y] = w[0];
            let [a, b] = w[1];
            let h = ((x - a).to_radians() / 2.).sin().powi(2)
                + x.to_radians().cos()
                    * a.to_radians().cos()
                    * ((y - b).to_radians() / 2.).sin().powi(2);
            12_742_000. * h.clamp(0., 1.).sqrt().asin()
        })
        .sum()
}
fn parse_gpx(bytes: &[u8]) -> Result<Vec<[f64; 2]>> {
    let mut r = Reader::from_reader(bytes);
    let mut v = Vec::new();
    let mut depth = 0;
    loop {
        let e = r.read_event().map_err(|_| "无法解析 GPX")?;
        if let Event::Start(t) | Event::Empty(t) = &e {
            if depth == 0 && t.local_name().as_ref() != b"gpx" {
                return Err("缺少 GPX 根节点".into());
            }
            if matches!(t.local_name().as_ref(), b"trkpt" | b"rtept") {
                let get = |k: &str| {
                    t.try_get_attribute(k)
                        .ok()
                        .flatten()
                        .and_then(|a| std::str::from_utf8(&a.value).ok()?.parse::<f64>().ok())
                        .ok_or("坐标字段无效")
                };
                let (a, b) = (get("lat")?, get("lon")?);
                if !(-90.0..=90.0).contains(&a) || !(-180.0..=180.0).contains(&b) {
                    return Err("路线坐标超出范围".into());
                }
                v.push([a, b]);
                if v.len() > 150000 {
                    return Err("单条路线最多支持 15 万个坐标".into());
                }
            }
        }
        match e {
            Event::Start(_) => {
                depth += 1;
                if depth > 128 {
                    return Err("嵌套过深".into());
                }
            }
            Event::End(_) => depth -= 1,
            Event::DocType(_) => return Err("不接受外部实体".into()),
            Event::Eof => break,
            _ => {}
        }
    }
    if v.len() < 2 || depth != 0 {
        return Err("没有找到完整轨迹".into());
    }
    Ok(v)
}
fn csv(s: &str) -> String {
    let safe = if s.trim_start().starts_with(['+', '-', '=', '@']) {
        format!("'{s}")
    } else {
        s.to_string()
    };
    format!("\"{}\"", safe.replace('"', "\"\""))
}
impl App {
    pub(crate) fn import_route(&self, p: &Path) -> Result<Value> {
        let points = parse_gpx(&bounded(p, 24 * MIB)?)?;
        let mut state = self.state()?;
        let id = new_id();
        let name = p.file_stem().unwrap_or_default().to_string_lossy();
        let info = json!({"id":id,"name":name,"distance":length_m(&points),"count":points.len()});
        let path = self.root.join("routes").join(format!("{id}.json"));
        write(
            &path,
            &serde_json::to_vec(&points).map_err(|_| "轨迹编码失败")?,
        )?;
        state["routes"]
            .as_array_mut()
            .unwrap()
            .insert(0, info.clone());
        self.persist(&state)?;
        Ok(info)
    }
    pub(crate) fn route(&self, id: &str) -> Result<Value> {
        let p = self
            .root
            .join("routes")
            .join(format!("{}.json", safe_id(id)?));
        read_json(&p)
    }
    pub(crate) fn export_route(&self, v: &Value, p: &Path) -> Result<Value> {
        let id = text(v, "id");
        let points = if v["activity"] == true {
            self.detail(id)?["route"].clone()
        } else {
            self.route(id)?
        };
        let points: Vec<[f64; 2]> = serde_json::from_value(points).map_err(|_| "坐标无效")?;
        if points.len() < 2 {
            return Err("缺少可导出的轨迹".into());
        }
        let mut doc=String::from("<gpx version=\"1.1\" creator=\"OrbitDesk\" xmlns=\"http://www.topografix.com/GPX/1/1\"><trk><trkseg>");
        for [a, b] in points {
            doc.push_str(&format!("<trkpt lat=\"{a}\" lon=\"{b}\"/>"))
        }
        doc.push_str("</trkseg></trk></gpx>");
        write(p, doc.as_bytes())?;
        Ok(json!(true))
    }
    pub(crate) fn export_csv(&self, p: &Path) -> Result<Value> {
        let acts = self.snapshot()?;
        let mut doc=String::from("\u{feff}日期,时间,名称,项目,距离（米）,时长（秒）,平均心率,爬升（米）,热量,训练负荷\r\n");
        for a in acts["activities"].as_array().ok_or("无活动")? {
            let row = [
                "day",
                "time",
                "name",
                "sport",
                "distanceMeters",
                "durationSeconds",
                "averageHR",
                "elevationGain",
                "calories",
                "trainingLoad",
            ]
            .map(|k| {
                if let Some(s) = a[k].as_str() {
                    csv(s)
                } else if a[k].is_number() {
                    a[k].to_string()
                } else {
                    String::new()
                }
            });
            doc.push_str(&row.join(","));
            doc.push_str("\r\n");
        }
        write(p, doc.as_bytes())?;
        Ok(json!(true))
    }
}
fn selections() -> &'static Mutex<HashMap<String, PathBuf>> {
    static REG: OnceLock<Mutex<HashMap<String, PathBuf>>> = OnceLock::new();
    REG.get_or_init(Mutex::default)
}
pub fn scan(folder: &Path) -> Result<Value> {
    let mut reg = selections().lock().map_err(|_| "请重试")?;
    reg.clear();
    let mut rows = vec![];
    let root = fs::canonicalize(folder).map_err(|_| "目录不可用")?;
    for f in fs::read_dir(root).map_err(|_| "无法读取目录")?.flatten() {
        let p = f.path();
        if !f.file_type().is_ok_and(|kind| kind.is_file())
            || !p
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("mp3"))
        {
            continue;
        }
        let id = new_id();
        let len = f.metadata().map_or(0, |m| m.len());
        rows.push(json!({"id":id,"name":f.file_name().to_string_lossy(),"bytes":len}));
        reg.insert(id, p);
    }
    rows.sort_by(|a, b| text(a, "name").cmp(text(b, "name")));
    Ok(json!(rows))
}
pub fn transfer(v: &Value, dst: &Path) -> Result<Value> {
    let reg = selections().lock().map_err(|_| "请重试")?;
    let (mut copied, mut skipped, mut failed) = (0, 0, 0);
    for k in v["ids"].as_array().ok_or("请先选择音乐文件")? {
        let src = reg
            .get(k.as_str().ok_or("文件编号无效")?)
            .ok_or("请重新选择源文件夹")?;
        let target = dst.join(src.file_name().ok_or("无效文件名")?);
        if !fs::symlink_metadata(src).is_ok_and(|s| s.is_file()) {
            failed += 1;
            continue;
        }
        let Ok(mut input) = fs::File::open(src) else {
            failed += 1;
            continue;
        };
        match fs::File::create_new(&target) {
            Ok(mut output) => {
                if std::io::copy(&mut input, &mut output)
                    .and_then(|_| output.sync_all())
                    .is_err()
                {
                    drop(output);
                    let _ = fs::remove_file(target);
                    failed += 1;
                } else {
                    copied += 1
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => skipped += 1,
            Err(_) => failed += 1,
        }
    }
    Ok(json!({"copied":copied,"skipped":skipped,"failed":failed}))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tracks() {
        let xml=br#"<gpx><trk><trkseg><trkpt lat="0" lon="0"/><trkpt lat="0" lon="1"/></trkseg></trk></gpx>"#;
        let p = parse_gpx(xml).unwrap();
        assert!((length_m(&p) - 111195.).abs() < 2.);
        assert!(parse_gpx(b"<gpx><trkpt lat='bad'/></gpx>").is_err());
        assert!(parse_gpx(b"<!DOCTYPE test><gpx/>").is_err());
        let app = App::local(true);
        let src = app.root.join("test.gpx");
        write(&src, xml).unwrap();
        let id = app.import_route(&src).unwrap()["id"].clone();
        let dest = app.root.join("out.gpx");
        app.export_route(&json!({"id":id}), &dest).unwrap();
        assert_eq!(parse_gpx(&fs::read(dest).unwrap()).unwrap(), p);
        let _ = fs::remove_dir_all(app.root);
    }
    #[test]
    fn output_safety() {
        assert_eq!(csv("=1+2"), "\"'=1+2\"");
        let app = App::local(true);
        let f = app.root.join("test.mp3");
        write(&f, b"fixture").unwrap();
        let src = scan(&app.root).unwrap();
        let ids = json!({"ids":[src[0]["id"]]});
        assert_eq!(transfer(&ids, &app.root).unwrap()["skipped"], 1);
        let dest = app.root.join("dest");
        fs::create_dir(&dest).unwrap();
        assert_eq!(transfer(&ids, &dest).unwrap()["copied"], 1);
        assert_eq!(fs::read(dest.join("test.mp3")).unwrap(), b"fixture");
        let _ = fs::remove_dir_all(app.root);
    }
}
