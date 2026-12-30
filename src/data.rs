use super::*;
use chrono::{DateTime, Datelike, Days, NaiveDate};
use rusqlite::{Connection, OpenFlags};
use std::collections::BTreeMap;

const APPLE_EPOCH: i64 = 978_307_200;
fn instant(v: &Value) -> Option<DateTime<Local>> {
    if let Some(s) = v.as_str() {
        return DateTime::parse_from_rfc3339(s)
            .ok()
            .map(|t| t.with_timezone(&Local));
    }
    let t = v.as_f64()? as i64;
    let ts = match t {
        n if n >= 1_000_000_000_000 => n / 1000,
        n if n >= 1_400_000_000 => n,
        n => n.checked_add(APPLE_EPOCH)?,
    };
    DateTime::from_timestamp(ts, 0).map(|u: DateTime<Utc>| u.with_timezone(&Local))
}
fn day(v: &Value) -> Option<NaiveDate> {
    if let Some(s) = v.as_str() {
        return date(s).ok();
    }
    NaiveDate::from_ymd_opt(
        v["year"].as_i64()?.try_into().ok()?,
        v["month"].as_u64()?.try_into().ok()?,
        v["day"].as_u64()?.try_into().ok()?,
    )
}
fn project(v: &Value, keys: &[&str]) -> Value {
    let mut s = json!({});
    for &k in keys {
        if !v[k].is_null() {
            s[k] = v[k].clone()
        }
    }
    s
}
fn workout(id: &str, v: &Value) -> Option<Value> {
    let time = instant(&v["start"])?;
    let mut s = project(
        v,
        &[
            "name",
            "sport",
            "durationSeconds",
            "distanceMeters",
            "averageHR",
            "calories",
            "trainingLoad",
            "elevationGain",
            "averageCadence",
            "averagePower",
        ],
    );
    s["id"] = json!(id);
    s["day"] = json!(time.format("%Y-%m-%d").to_string());
    s["time"] = json!(time.format("%H:%M").to_string());
    let meters = v["distanceMeters"].as_f64().unwrap_or_default();
    if meters > 10. {
        s["paceSeconds"] = json!((v["durationSeconds"].as_f64().unwrap_or_default() * 1000.
            / meters)
            .round() as i64);
    }
    Some(s)
}
pub fn trail(points: &Value) -> Vec<[f64; 2]> {
    points
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|pt| {
            let (lat, lon) = (pt[0].as_f64()?, pt[1].as_f64()?);
            if lat.abs() > 90. || lon.abs() > 180. || (lat == 0. && lon == 0.) {
                None
            } else {
                Some([lat, lon])
            }
        })
        .collect()
}
fn details(v: &Value) -> Value {
    let streams = &v["streams"];
    let mut out = json!({"route":trail(&v["route"]),"laps":v["laps"],"sets":v["sets"]});
    for k in [
        "hr",
        "elevationM",
        "powerW",
        "cadence",
        "speedMps",
        "elapsedS",
    ] {
        if let Some(items) = streams[k].as_array() {
            let step = items.len().div_ceil(1500).max(1);
            out[k] = json!(items.iter().step_by(step).collect::<Vec<_>>());
        }
    }
    out
}
impl App {
    fn conn(&self) -> Result<Connection> {
        let path = self.clink.join("clink.db");
        let db = Connection::open_with_flags(
            &path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .map_err(|_| "无法只读打开 C-LINK 数据库")?;
        db.busy_timeout(std::time::Duration::from_millis(2000))
            .map_err(|_| "数据库被占用")?;
        Ok(db)
    }
    pub fn snapshot(&self) -> Result<Value> {
        let mut acts = Vec::new();
        let mut health = BTreeMap::<String, Value>::new();
        let mut watch = Value::Null;
        let mut skipped = 0;
        let today = Local::now().date_naive();
        let source = self.clink.join("clink.db").is_file() && !self.demo;
        if self.demo {
            for i in 0..28 {
                let d = today.checked_sub_days(Days::new(i)).unwrap().to_string();
                health.insert(d.clone(),json!({"day":d,"steps":7300+i*529%7400,"restingHR":51+i%5,"hrv":61+i*13%27,"sleepMinutes":420+i*17%75,"deepMinutes":92,"remMinutes":95,"exerciseMinutes":62,"calories":537,"sleepScore":87+i%9}));
                if i % 3 != 2 {
                    let (name, sport, km) = match i % 4 {
                        0 => ("滨河晨跑", "跑步", 8.4),
                        1 => ("山间穿越", "徒步", 12.6),
                        2 => ("节奏训练", "跑步", 5.3),
                        _ => ("沿江骑行", "骑行", 26.2),
                    };
                    acts.push(json!({"day":d,"time":"07:20","id":format!("demo-{i}"),"name":name,"sport":sport,"distanceMeters":km*1000.0,"averageHR":135+i%13,"calories":410+i*12,"durationSeconds":2537+i*120,"elevationGain":110+i*8,"trainingLoad":75+i*3,"paceSeconds":((2537.+i as f64*120.)/km) as i64}));
                }
            }
            watch = json!({"model":"NOMAD","battery":{"percent":86},"storage":{"usedBytes":3600000000_i64,"totalBytes":32000000000_i64},"via":"演示"});
        } else if source {
            let db = self.conn()?;
            let mut stmt=db.prepare("SELECT collection,id,body FROM items WHERE deleted=0 AND collection IN ('watch.state','activity','health.day','health.night') AND length(body)<1048576 ORDER BY updated_at").map_err(|_|"无法识别本机 C-LINK 的数据结构")?;
            let rows = stmt
                .query_map([], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                    ))
                })
                .map_err(|_| "无法加载本地数据")?;
            for row in rows {
                let Ok((kind, id, body)) = row else {
                    skipped += 1;
                    continue;
                };
                let Ok(v) = serde_json::from_str::<Value>(&body) else {
                    skipped += 1;
                    continue;
                };
                match kind.as_str() {
                    "activity" => {
                        if let Some(w) = workout(&id, &v) {
                            acts.push(w)
                        } else {
                            skipped += 1
                        }
                    }
                    "watch.state" => {
                        watch = project(
                            &v,
                            &["model", "name", "firmware", "via", "battery", "storage"],
                        );
                        watch["readAt"] =
                            json!(instant(&v["syncedAt"])
                                .map(|t| t.format("%Y-%m-%d %H:%M").to_string()));
                    }
                    _ => {
                        let Some(d) = day(&v["day"]).map(|q| q.to_string()) else {
                            skipped += 1;
                            continue;
                        };
                        let entry = health.entry(d.clone()).or_insert_with(|| json!({"day":d}));
                        for &k in &[
                            "steps",
                            "calories",
                            "exerciseMinutes",
                            "stress",
                            "hrv",
                            "restingHR",
                            "averageHR",
                            "sleepMinutes",
                            "sleepScore",
                            "deepMinutes",
                            "lightMinutes",
                            "remMinutes",
                            "awakeMinutes",
                            "chronicLoad",
                            "acuteLoad",
                            "loadRatio",
                        ] {
                            if v[k].is_number() {
                                entry[k] = v[k].clone()
                            }
                        }
                        if v["totalMinutes"].is_number() {
                            entry["sleepMinutes"] = v["totalMinutes"].clone()
                        }
                        if v["score"].is_number() {
                            entry["sleepScore"] = v["score"].clone()
                        }
                    }
                }
            }
        }
        acts.sort_by(|a, b| {
            (text(b, "day"), text(b, "time")).cmp(&(text(a, "day"), text(a, "time")))
        });
        let week = today
            .checked_sub_days(Days::new(today.weekday().num_days_from_monday() as u64))
            .unwrap();
        let mut totals = [0.0_f64; 5];
        let days: Vec<Value> = (0..7)
            .map(|i| {
                let dt = week.checked_add_days(Days::new(i)).unwrap().to_string();
                let mut meters = 0.;
                for a in acts.iter().filter(|q| q["day"] == dt) {
                    meters += a["distanceMeters"].as_f64().unwrap_or_default();
                    totals[1] += a["durationSeconds"].as_f64().unwrap_or_default();
                    totals[2] += a["trainingLoad"].as_f64().unwrap_or_default();
                    totals[3] += a["calories"].as_f64().unwrap_or_default();
                    totals[4] += 1.;
                }
                totals[0] += meters;
                json!({"day":dt,"meters":meters})
            })
            .collect();
        Ok(
            json!({"source":source,"activities":acts,"health":health.into_values().rev().collect::<Vec<_>>(),"watch":watch,"week":days,"totals":totals,"skipped":skipped}),
        )
    }
    pub fn detail(&self, id: &str) -> Result<Value> {
        if self.demo {
            let route: Vec<_> = (0..250)
                .map(|i| {
                    let t = i as f64 / 40.;
                    [
                        30. + 0.009 * t.cos() + 0.003 * (t * 5.).sin(),
                        110. + 0.015 * t.sin(),
                    ]
                })
                .collect();
            let hr: Vec<_> = (0..180)
                .map(|i| {
                    110. + (i as f64 / 23.).sin() * 17.
                        + (i as f64 / 3.4).cos() * 6.
                        + i as f64 / 6.
                })
                .collect();
            return Ok(json!({"route":route,"hr":hr,"laps":[]}));
        }
        let db = self.conn()?;
        let body:String=db.query_row("SELECT body FROM items WHERE collection='activity.detail' AND id=?1 AND deleted=0 AND length(body)<67108864",[id],|r|r.get(0)).map_err(|_|"该活动没有可用的本地详情")?;
        let v: Value = serde_json::from_str(&body).map_err(|_| "活动详情格式不兼容")?;
        Ok(details(&v))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clock_types() {
        for ts in [721692800_i64, 1700000000, 1700000000000] {
            assert_eq!(instant(&json!(ts)).unwrap().timestamp(), 1700000000);
        }
    }
    #[test]
    fn safe_route() {
        assert_eq!(
            trail(&json!([[31, 111], [93, 10], [10, 322], null])),
            vec![[31., 111.]]
        )
    }
    #[test]
    fn db_readonly() {
        let mut app = App::local(true);
        app.demo = false;
        app.clink = app.root.clone();
        fs::create_dir_all(&app.root).unwrap();
        let db = Connection::open(app.clink.join("clink.db")).unwrap();
        db.execute_batch("CREATE TABLE items(collection TEXT, id TEXT, body TEXT, deleted INT, updated_at TEXT);").unwrap();
        for (kind, id, row) in [
            (
                "health.day",
                "a",
                json!({"day":{"year":2026,"month":12,"day":21},"steps":9600}),
            ),
            (
                "health.night",
                "b",
                json!({"day":"2026-12-21","totalMinutes":505}),
            ),
            (
                "activity",
                "c",
                json!({"start":721692800,"distanceMeters":2000,"durationSeconds":660}),
            ),
            ("hub.session", "d", json!({"ignore":true})),
        ] {
            db.execute(
                "INSERT INTO items VALUES(?,?,?,0,'')",
                [kind, id, &row.to_string()],
            )
            .unwrap();
        }
        let s = app.snapshot().unwrap();
        assert_eq!(s["health"][0]["steps"], 9600);
        assert_eq!(s["health"][0]["sleepMinutes"], 505);
        assert_eq!(s["activities"][0]["paceSeconds"], 330);
        assert!(!s.to_string().contains("ignore"));
        assert!(app
            .conn()
            .unwrap()
            .execute("DELETE FROM items", [])
            .is_err());
        drop(db);
        let _ = fs::remove_dir_all(app.root);
    }
}
