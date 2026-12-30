//! User-started stdio adapter. Deliberately exposes watch faces only.
use super::*;
use std::io::{self, BufRead};

fn tools() -> Value {
    let key = json!({"type":"object","required":["id"],"properties":{"id":{"type":"string"}}});
    json!([
        {"name":"list_projects","description":"列出本地表盘及来源","inputSchema":{"type":"object","properties":{}}},
        {"name":"get_document","description":"读取单个表盘设计，可能包含较大的图片","inputSchema":key},
        {"name":"render_preview","description":"读取已保存的预览快照","inputSchema":key},
        {"name":"validate","description":"检查工程、图片和动画帧","inputSchema":key},
        {"name":"save_copy","description":"在 OrbitDesk 新建副本，可调整时分秒字体比例、坐标和图层可见性。保留原件。",
         "inputSchema":{"type":"object","required":["id","name"],"properties":{
           "id":{"type":"string"},"name":{"type":"string"},"layer":{"type":"string","enum":["hours","minutes","seconds","heartRate","dateDay","dateMonth"]},
           "dx":{"type":"integer","minimum":-800,"maximum":800},"dy":{"type":"integer","minimum":-800,"maximum":800},
           "scale":{"type":"number","minimum":0.4,"maximum":2.0},"visible":{"type":"boolean"}}}}
    ])
}
fn call(app: &App, name: &str, v: &Value) -> Result<Value> {
    let id = text(v, "id");
    match name {
        "list_projects" => {
            let mut list = app.list_faces()?;
            for row in &mut list {
                row.as_object_mut().unwrap().remove("preview");
            }
            Ok(json!({"projects":list}))
        }
        "get_document" => app.face(id),
        "validate" => {
            faces::validate(&app.face(id)?)?;
            Ok(json!({"valid":true}))
        }
        "render_preview" => {
            let list = app.list_faces()?;
            let row = list.iter().find(|x| x["id"] == id).ok_or("未找到工程")?;
            let data = text(row, "preview")
                .strip_prefix("data:image/png;base64,")
                .ok_or("此工程未保存缩略图")?;
            Ok(json!({"image":data}))
        }
        "save_copy" => {
            let mut p = app.face(id)?;
            p["name"] = json!(title(v, "name")?);
            let layer = text(v, "layer");
            if !layer.is_empty() {
                let group = match layer {
                    "hours" | "minutes" | "seconds" => "timeStyles",
                    "heartRate" => "metricStyles",
                    "dateDay" | "dateMonth" => "dateStyles",
                    _ => return Err("不支持该图层".into()),
                };
                let d = &mut p["design"];
                for k in ["dx", "dy"] {
                    if !v[k].is_null() {
                        let n = v[k]
                            .as_i64()
                            .filter(|n| (-800..=800).contains(n))
                            .ok_or("坐标无效")?;
                        d["layoutOffsets"][layer][k] = json!(n);
                    }
                }
                if let Some(b) = v["visible"].as_bool() {
                    d["layerVisibility"][layer] = json!(b);
                }
                if let Some(n) = v["scale"].as_f64() {
                    if !(0.4..=2.).contains(&n) {
                        return Err("比例无效".into());
                    }
                    d[group][layer]["scale"] = json!(n)
                }
            }
            app.save_face(&json!({"project":p}))
        }
        _ => Err("未知工具".into()),
    }
}
pub fn request(app: &App, q: &Value) -> Option<Value> {
    let id = q.get("id")?;
    let params = &q["params"];
    let result = match text(q, "method") {
        "initialize" => {
            json!({"protocolVersion":"2025-06-18","capabilities":{"tools":{}},"serverInfo":{"name":"orbitdesk","version":env!("CARGO_PKG_VERSION")}})
        }
        "ping" => json!({}),
        "tools/list" => json!({"tools":tools()}),
        "tools/call" => match call(app, text(params, "name"), &params["arguments"]) {
            Ok(data) if data["image"].is_string() => {
                json!({"content":[{"type":"image","data":data["image"],"mimeType":"image/png"}]})
            }
            Ok(data) => json!({"content":[{"type":"text","text":data.to_string()}]}),
            Err(e) => json!({"isError":true,"content":[{"type":"text","text":e}]}),
        },
        _ => {
            return Some(
                json!({"jsonrpc":"2.0","id":id,"error":{"code":-32601,"message":"Unknown method"}}),
            )
        }
    };
    Some(json!({"jsonrpc":"2.0","id":id,"result":result}))
}
pub fn serve(app: &App) {
    for line in io::stdin()
        .lock()
        .lines()
        .map_while(std::result::Result::ok)
    {
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(q) => request(app, &q),
            Err(_) => Some(
                json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"Parse error"}}),
            ),
        };
        if let Some(v) = reply {
            println!("{v}")
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn isolated() {
        let a = App::local(true);
        assert!(call(&a, "activity", &json!({})).is_err());
        let r = call(
            &a,
            "save_copy",
            &json!({"name":"试用","id":"preset:2","layer":"hours","dx":11}),
        )
        .unwrap();
        let p = a.face(text(&r, "id")).unwrap();
        assert_eq!(p["design"]["layoutOffsets"]["hours"]["dx"], 11);
        assert_eq!(
            a.face("preset:2").unwrap()["design"]["layoutOffsets"],
            json!({})
        );
        let _ = fs::remove_dir_all(a.root);
    }
}
