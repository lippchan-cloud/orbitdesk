# 使用和测试

## 桌面与自动化

`orbitdesk` 默认启动桌面窗口。已安装的应用也可直接执行 `~/Applications/OrbitDesk.app/Contents/MacOS/orbitdesk`。

| 参数 | 行为 |
| --- | --- |
| `--watch` | 直接打开「我的手表」，等待用户主动搜索 |
| `--demo` | 使用生成的训练数据、内置模板和模拟手表，不打开用户的 C-LINK 库 |
| `--check` | 读取本机工程与数据库，输出不包含记录内容的兼容性计数。计数包括三个内置模板 |
| `--ui-test` | 使用真实 WKWebView 遍历页面和设计，检查绘制、拖动所用偏移参数、模拟控件和撤销。结合 `--demo` 可在临时目录测试副本与日历 |
| `--showcase` | 强制使用演示数据，在当前目录生成四张 PNG。请在空目录运行 |
| `--mcp` | 启动标准输入输出 MCP 工具，按行读写 JSON-RPC |

## 蓝牙连接

1. 从安装好的 `OrbitDesk.app` 启动，打开「我的手表」。唤醒手表、靠近 Mac，点「搜索手表」。应用首次发起搜索时才请求蓝牙权限。单独运行未打包的可执行文件可能没有 macOS 所需的权限说明。
2. 允许访问后搜索 15 秒。列表包含符合名称或服务特征的设备。多台同名设备可按标识末四位和信号强度区分。确认设备后点「连接」，可随时停止搜索或取消连接。
3. 蓝牙连接后会查询高驰控制服务和标准电量、设备信息服务。即使能发现控制特征，COROS 账号仍未在 OrbitDesk 绑定。连接后和点击「读取手表」时会读取信号及可用字段。界面不会用 C-LINK 历史值填补空缺。
4. 离开此页仍保持连接。点击「断开连接」或退出应用可释放本次连接。断开或意外掉线后可从本次搜索结果重连。下次打开需重新搜索。

### 排查

- 如果未授权，在 macOS「系统设置 → 隐私与安全性 → 蓝牙」允许 OrbitDesk，再重新搜索。
- 如果没有发现手表或连接超时，先检查 Mac 蓝牙开关，打开手表配对界面，必要时暂时断开手机或其他客户端与手表的连接。无需删除绑定或重置手表。
- 如果只能看到信号，表明本次未能读取其他字段。可检查手表是否有待处理的系统配对提示。账号授权、活动同步和下发表盘仍通过原客户端完成。
- `--demo`、`--showcase` 和 `--ui-test` 均模拟蓝牙，不访问真实手表。真机验收时请在正常模式下检查扫描、连接、读取、断开及重连。

## MCP 配置

已有 C-LINK 服务可继续保留。下面的例子假定应用安装在用户的 Applications 目录。将命令改成实际可执行文件的绝对路径。

```toml
[mcp_servers.orbitdesk]
command = "/path/to/OrbitDesk.app/Contents/MacOS/orbitdesk"
args = ["--mcp"]
```

- `list_projects` 列出来源和编号。
- `get_document` 使用列表返回的 `id`，读取完整工程。图片可能较大。
- `render_preview` 返回最近保存的缩略图，未生成缩略图的工程会报告错误。
- `validate` 检查基本结构、图片和动画帧信息。
- `save_copy` 使用源 `id` 和新 `name` 另存到 OrbitDesk。本地变更支持 `layer`、`dx`、`dy`、`scale`、`visible`，偏移量按模板的 800 单位画布计算。不会写回 C-LINK。

只有受信任的 MCP 客户端应启用此配置。工具可以读取完整的本地表盘工程并创建副本。配置示例没有监听地址或鉴权凭证。

## 验证

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
./scripts/test-bluetooth.sh
cargo run --locked -- --ui-test --demo
cargo run --locked -- --check
./scripts/package.sh
(cd dist && shasum -a 256 -c OrbitDesk-macOS-arm64.zip.sha256)
codesign --verify --strict dist/OrbitDesk.app
```

测试使用临时文件。演示数据只用来检查界面，实际健康记录以设备采集结果为准。
