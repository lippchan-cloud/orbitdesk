//! Transport state owned by Rust. The native central delivers callbacks on the main queue.
//! Device identifiers stay in memory and expire when the next scan starts.
use crate::{text, Result};
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Phase {
    #[default]
    Idle,
    Starting,
    Scanning,
    Connecting,
    Inspecting,
    Connected,
    Disconnecting,
    Failed,
}
impl Phase {
    fn name(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Starting => "starting",
            Self::Scanning => "scanning",
            Self::Connecting => "connecting",
            Self::Inspecting => "inspecting",
            Self::Connected => "connected",
            Self::Disconnecting => "disconnecting",
            Self::Failed => "failed",
        }
    }
}

#[derive(Default)]
pub struct Session {
    phase: Phase,
    generation: u64,
    peers: BTreeMap<String, Value>,
    selected: Option<String>,
    live: Value,
    message: &'static str,
    radio: String,
    revision: u64,
}
fn cleaned(s: &str) -> String {
    s.chars()
        .filter(|c| {
            !c.is_control() && !matches!(*c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
        })
        .take(64)
        .collect::<String>()
        .trim()
        .to_string()
}
fn dbm(v: &Value) -> Option<i64> {
    v["rssi"].as_i64().filter(|n| (-127..=20).contains(n))
}
fn candidate(v: &Value) -> Option<Value> {
    let id = crate::safe_id(text(v, "id")).ok()?;
    let name = cleaned(text(v, "name"));
    let display = name.to_ascii_uppercase();
    let service = v["service"] == true;
    if !service && !display.starts_with("COROS") && !display.starts_with("NOMAD") {
        return None;
    }
    Some(
        json!({"id":id,"name":if name.is_empty(){"COROS 手表"}else{&name},"rssi":dbm(v),"service":service}),
    )
}
impl Session {
    fn change(&mut self, phase: Phase, message: &'static str, actions: &mut Vec<Value>) {
        self.phase = phase;
        self.message = message;
        self.generation = self.generation.wrapping_add(1);
        let seconds = match phase {
            Phase::Starting => 60,
            Phase::Scanning => 15,
            Phase::Connecting => 18,
            Phase::Inspecting => 12,
            Phase::Disconnecting => 6,
            _ => 0,
        };
        if seconds > 0 {
            actions.push(json!({"op":"timer","generation":self.generation,"seconds":seconds}));
        }
    }
    fn start_scan(&mut self, commands: &mut Vec<Value>) {
        self.peers.clear();
        self.selected = None;
        self.live = Value::Null;
        self.change(Phase::Scanning, "正在寻找附近的高驰手表", commands);
        commands.push(json!({"op":"scan"}));
    }
    fn end(&mut self, phase: Phase, status: &'static str, commands: &mut Vec<Value>) {
        if self.phase == Phase::Scanning {
            commands.push(json!({"op":"stop"}));
        }
        if self.selected.is_some() {
            commands.push(json!({"op":"clear"}));
        }
        self.live = Value::Null;
        self.selected = None;
        self.change(phase, status, commands);
    }
    fn matches(&self, e: &Value) -> bool {
        self.selected.as_deref() == Some(text(e, "id"))
    }
    fn snapshot(&self) -> Value {
        let mut rows: Vec<_> = self.peers.values().collect();
        rows.sort_by_key(|v| std::cmp::Reverse(dbm(v).unwrap_or(-128)));
        json!({"phase":self.phase.name(),"message":self.message,"revision":self.revision,
            "devices":rows,"active":self.selected.as_ref().and_then(|k|self.peers.get(k)),
            "live":self.live,"radio":self.radio})
    }
    fn accept(&mut self, e: &Value, ops: &mut Vec<Value>) -> Result<()> {
        let action = text(e, "op");
        let p = self.phase;
        let available = matches!(p, Phase::Idle | Phase::Failed);
        match action {
            "status" => return Ok(()),
            "scan" if available => {
                self.change(Phase::Starting, "正在等待 macOS 蓝牙授权", ops);
                ops.push(json!({"op":"start"}));
            }
            "stop" if matches!(p, Phase::Scanning | Phase::Starting) => {
                self.end(Phase::Idle, "搜索已停止", ops);
            }
            "radio" => {
                let state = text(e, "state");
                if state == "ready" {
                    self.radio = "ready".into();
                    if p == Phase::Starting {
                        self.start_scan(ops)
                    } else if available {
                        self.change(Phase::Idle, "蓝牙已就绪", ops)
                    }
                } else if state == "unknown" && p == Phase::Starting {
                    return Ok(());
                } else {
                    let msg = match state {
                        "denied" => {
                            "请在系统设置的「隐私与安全性 → 蓝牙」中允许 OrbitDesk 使用蓝牙"
                        }
                        "off" => "蓝牙已关闭，请在 Mac 控制中心打开蓝牙",
                        "unsupported" => "这台 Mac 不支持低功耗蓝牙",
                        "restricted" => "系统限制了此应用的蓝牙访问",
                        _ => "蓝牙正在重置，请稍后重试",
                    };
                    self.radio = state.to_owned();
                    self.peers.clear();
                    self.end(Phase::Failed, msg, ops);
                }
            }
            "found" if p == Phase::Scanning => {
                if let Some(mut item) = candidate(e) {
                    let key = text(e, "id");
                    if let Some(prev) = self.peers.get(key) {
                        // Ignore small RSSI fluctuations so buttons do not jump while picking a watch.
                        if dbm(&item).is_none()
                            || dbm(&item)
                                .zip(dbm(prev))
                                .is_some_and(|(v, old)| v.abs_diff(old) < 6)
                        {
                            item["rssi"] = prev["rssi"].clone();
                        }
                        if prev["service"] == true {
                            item["service"] = json!(true)
                        }
                        if text(e, "name").is_empty() {
                            item["name"] = prev["name"].clone();
                        }
                        if *prev == item {
                            return Ok(());
                        }
                    } else if self.peers.len() >= 64 {
                        return Ok(());
                    }
                    self.peers.insert(key.to_string(), item);
                } else {
                    return Ok(());
                }
            }
            "connect" if available || p == Phase::Scanning => {
                let id = text(e, "id");
                if self.radio != "ready" || !self.peers.contains_key(id) {
                    return Err("手表已失效，请重新搜索".into());
                }
                if p == Phase::Scanning {
                    ops.push(json!({"op":"stop"}))
                }
                self.selected = Some(id.into());
                self.live = Value::Null;
                self.change(Phase::Connecting, "正在建立蓝牙连接", ops);
                ops.push(json!({"op":"connect","id":id}));
            }
            "linked" if self.matches(e) && p == Phase::Connecting => {
                self.change(Phase::Inspecting, "蓝牙链路已连接，正在检查手表服务", ops);
                ops.push(json!({"op":"discover"}));
            }
            "profile" if self.matches(e) && p == Phase::Inspecting => {
                let control = e["control"] == true;
                let battery = e["hasBattery"] == true;
                let info = e["hasInfo"] == true;
                self.live = json!({"control":control,"hasBattery":battery,"hasInfo":info});
                self.change(
                    Phase::Connected,
                    if control {
                        "已识别 COROS 蓝牙控制通道"
                    } else {
                        "已建立蓝牙链路，未发现可用的 COROS 控制通道"
                    },
                    ops,
                );
                ops.push(json!({"op":"read"}));
            }
            "reading" if self.matches(e) && p == Phase::Connected => {
                if let Some(n) = dbm(e) {
                    self.live["rssi"] = json!(n)
                }
                if let Some(n) = e["battery"].as_u64().filter(|n| *n <= 100) {
                    self.live["battery"] = json!(n)
                }
                for key in ["model", "firmware"] {
                    let value = cleaned(text(e, key));
                    if !value.is_empty() {
                        self.live[key] = json!(value)
                    }
                }
                if e["unreadable"] == true {
                    self.live["partial"] = json!(true)
                }
            }
            "refresh" if p == Phase::Connected => {
                self.live = json!({"control":self.live["control"],"hasBattery":self.live["hasBattery"],"hasInfo":self.live["hasInfo"]});
                ops.push(json!({"op":"read"}))
            }
            "disconnect"
                if matches!(p, Phase::Connecting | Phase::Inspecting | Phase::Connected) =>
            {
                self.live = Value::Null;
                self.change(Phase::Disconnecting, "正在断开连接", ops);
                ops.push(json!({"op":"cancel"}));
            }
            "lost" if self.matches(e) => match p {
                Phase::Disconnecting => self.end(Phase::Idle, "蓝牙连接已断开", ops),
                Phase::Connecting => self.end(
                    Phase::Failed,
                    "连接失败，请唤醒手表并检查是否被其他客户端占用",
                    ops,
                ),
                _ => self.end(
                    Phase::Failed,
                    "手表连接已中断，可选择原设备重连或重新搜索",
                    ops,
                ),
            },
            "probeFailed" if self.matches(e) && p == Phase::Inspecting => self.end(
                Phase::Failed,
                "未能读取手表服务，请检查手表的配对提示后重试",
                ops,
            ),
            "timeout" if e["generation"].as_u64() == Some(self.generation) => match p {
                Phase::Starting => self.end(Phase::Failed, "等待授权超时，请检查系统蓝牙权限", ops),
                Phase::Scanning => self.end(
                    Phase::Idle,
                    if self.peers.is_empty() {
                        "未发现高驰手表，请让手表进入配对界面后重试"
                    } else {
                        "搜索完成，请选择你的手表"
                    },
                    ops,
                ),
                Phase::Connecting => self.end(Phase::Failed, "连接超时，请靠近手表后重试", ops),
                Phase::Inspecting => self.end(Phase::Failed, "服务查询超时，请重新连接", ops),
                Phase::Disconnecting => self.end(Phase::Idle, "已取消当前连接", ops),
                _ => return Ok(()),
            },
            "found" | "linked" | "lost" | "profile" | "reading" | "timeout" | "probeFailed" => {
                return Ok(())
            }
            _ => return Err("当前连接状态不允许此操作".into()),
        }
        self.revision = self.revision.wrapping_add(1);
        Ok(())
    }
    pub fn event(&mut self, e: &Value) -> Value {
        let mut actions = vec![];
        let result = self.accept(e, &mut actions);
        json!({"code":if result.is_ok(){200}else{10002},"msg":result.err().unwrap_or_else(||"成功".into()),"data":self.snapshot(),"actions":actions})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn scanning() -> Session {
        let mut s = Session::default();
        let start = s.event(&json!({"op":"scan"}));
        assert_eq!(start["actions"][1]["op"], "start");
        let ready = s.event(&json!({"op":"radio","state":"ready"}));
        assert_eq!(ready["actions"][1]["op"], "scan");
        s.event(&json!({"op":"found","id":"watch","name":"COROS NOMAD","rssi":-59}));
        s
    }
    fn connecting() -> Session {
        let mut s = scanning();
        let select = s.event(&json!({"op":"connect","id":"watch"}));
        assert_eq!(select["actions"][0]["op"], "stop");
        assert_eq!(select["actions"][2]["op"], "connect");
        s
    }
    fn inspecting() -> Session {
        let mut s = connecting();
        let linked = s.event(&json!({"op":"linked","id":"watch"}));
        assert_eq!(linked["actions"][1]["op"], "discover");
        s
    }
    fn connected() -> Session {
        let mut s = inspecting();
        let profile = s.event(
            &json!({"op":"profile","id":"watch","control":true,"hasBattery":true,"hasInfo":true}),
        );
        assert_eq!(profile["actions"][0]["op"], "read");
        s
    }
    fn timeout(s: &mut Session) -> Value {
        let generation = s.generation;
        s.event(&json!({"op":"timeout","generation":generation}))
    }
    #[test]
    fn idle_never_asks_for_access_or_starts_scanning() {
        let mut s = Session::default();
        assert_eq!(s.event(&json!({"op":"status"}))["actions"], json!([]));
        s.event(&json!({"op":"scan"}));
        s.event(&json!({"op":"stop"}));
        let late = s.event(&json!({"op":"radio","state":"ready"}));
        assert_eq!(late["actions"], json!([]));
        assert_eq!(s.phase, Phase::Idle);
    }
    #[test]
    fn permission_and_radio_failures_are_recoverable() {
        for state in ["off", "denied", "unsupported", "restricted", "resetting"] {
            let mut s = connected();
            let fail = s.event(&json!({"op":"radio","state":state}));
            assert_eq!(fail["actions"][0]["op"], "clear");
            assert!(s.peers.is_empty() && s.selected.is_none() && s.live.is_null());
            assert_eq!(s.phase, Phase::Failed);
            let on = s.event(&json!({"op":"radio","state":"ready"}));
            assert_eq!(on["actions"], json!([]));
            assert_eq!(s.event(&json!({"op":"scan"}))["code"], 200);
        }
    }
    #[test]
    fn scan_filters_and_merges_only_valid_candidates() {
        let mut s = scanning();
        s.event(&json!({"op":"found","id":"foreign","name":"Speaker","rssi":-10}));
        s.event(&json!({"op":"found","id":"../","name":"COROS"}));
        s.event(&json!({"op":"found","id":"watch","service":true, "rssi":127}));
        s.event(&json!({"op":"found","id":"other","service":true, "rssi":-41}));
        s.event(&json!({"op":"found","id":"third","name":"nomad","rssi":127}));
        let data = s.snapshot();
        assert_eq!(s.peers.len(), 3);
        assert_eq!(data["devices"][0]["id"], "other");
        assert_eq!(data["devices"][1]["name"], "COROS NOMAD");
        assert_eq!(data["devices"][1]["service"], true);
        assert_eq!(data["devices"][1]["rssi"], -59);
        assert!(data["devices"][2]["rssi"].is_null());
        let wrong = s.event(&json!({"op":"connect","id":"foreign"}));
        assert_eq!(wrong["code"], 10002);
        assert_eq!(wrong["actions"], json!([]));
        let done = timeout(&mut s);
        assert_eq!(done["actions"][0]["op"], "stop");
        assert_eq!(s.event(&json!({"op":"connect","id":"watch"}))["code"], 200);
    }
    #[test]
    fn stale_timer_and_wrong_peripheral_are_ignored() {
        let mut s = connecting();
        let generation = s.generation;
        s.event(&json!({"op":"linked","id":"other"}));
        assert_eq!(s.phase, Phase::Connecting);
        s.event(&json!({"op":"linked","id":"watch"}));
        s.event(&json!({"op":"timeout","generation":generation}));
        s.event(&json!({"op":"lost","id":"other"}));
        assert_eq!(s.phase, Phase::Inspecting);
        let abort = timeout(&mut s);
        assert_eq!(abort["actions"][0]["op"], "clear");
        assert_eq!(s.phase, Phase::Failed);
        s.event(&json!({"op":"profile","id":"watch","control":true}));
        assert!(s.live.is_null());
    }
    #[test]
    fn readings_validate_and_refresh_instead_of_reusing_cached_values() {
        let mut s = connected();
        s.event(&json!({"op":"reading","id":"watch","battery":101,"rssi":127,"firmware":"\u{202e}V1\n"}));
        assert!(s.live["battery"].is_null() && s.live["rssi"].is_null());
        assert_eq!(s.live["firmware"], "V1");
        s.event(&json!({"op":"reading","id":"watch","battery":0,"rssi":-42,"model":"NOMAD"}));
        s.event(&json!({"op":"reading","id":"elsewhere","battery":33}));
        assert_eq!(s.live["battery"], 0);
        assert_eq!(s.live["rssi"], -42);
        assert_eq!(
            s.event(&json!({"op":"refresh"}))["actions"][0]["op"],
            "read"
        );
        assert!(s.live["battery"].is_null());
        assert_eq!(s.live["control"], true);
        s.event(&json!({"op":"reading","id":"watch","unreadable":true}));
        assert_eq!(s.live["partial"], true);
    }
    #[test]
    fn disconnect_and_timeout_clean_up_for_retry() {
        for mut s in [connecting(), inspecting(), connected()] {
            let cancel = s.event(&json!({"op":"disconnect"}));
            assert_eq!(cancel["actions"][1]["op"], "cancel");
            s.event(&json!({"op":"linked","id":"watch"}));
            assert_eq!(s.phase, Phase::Disconnecting);
            timeout(&mut s);
            assert_eq!(s.phase, Phase::Idle);
            assert!(s.live.is_null() && s.selected.is_none());
            assert_eq!(s.event(&json!({"op":"connect","id":"watch"}))["code"], 200);
            timeout(&mut s);
            assert_eq!(s.phase, Phase::Failed);
        }
    }
    #[test]
    fn link_without_control_and_unexpected_loss() {
        let mut s = inspecting();
        s.event(&json!({"op":"profile","id":"watch"}));
        assert_eq!(s.live["control"], false);
        assert_eq!(s.phase, Phase::Connected);
        s.event(&json!({"op":"lost","id":"watch"}));
        assert_eq!(s.phase, Phase::Failed);
        assert!(s.live.is_null() && s.selected.is_none());
        assert_eq!(s.event(&json!({"op":"connect","id":"watch"}))["code"], 200);
        assert_eq!(s.event(&json!({"op":"scan"}))["code"], 10002);
    }
    #[test]
    fn failed_inspection_drops_link() {
        let mut s = inspecting();
        let result = s.event(&json!({"op":"probeFailed","id":"watch"}));
        assert_eq!(result["actions"][0]["op"], "clear");
        assert!(s.live.is_null() && s.phase == Phase::Failed);
    }
}
