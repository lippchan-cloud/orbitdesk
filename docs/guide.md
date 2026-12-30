# 使用和测试

## 桌面与自动化

`orbitdesk` 默认启动桌面窗口。已安装的应用也可直接执行 `~/Applications/OrbitDesk.app/Contents/MacOS/orbitdesk`。

| 参数 | 行为 |
| --- | --- |
| `--demo` | 使用生成的训练数据和内置模板，不打开用户的 C-LINK 库 |
| `--check` | 读取本机工程与数据库，输出不包含记录内容的兼容性计数。计数包括三个内置模板 |
| `--ui-test` | 使用真实 WKWebView 遍历页面和设计，检查绘制、拖动所用偏移参数、模拟控件和撤销。结合 `--demo` 可在临时目录测试副本与日历 |
| `--showcase` | 强制使用演示数据，在当前目录生成三张 PNG。请在空目录运行 |
| `--mcp` | 启动标准输入输出 MCP 工具，按行读写 JSON-RPC |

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
cargo run --locked -- --ui-test --demo
cargo run --locked -- --check
./scripts/package.sh
(cd dist && shasum -a 256 -c OrbitDesk-macOS-arm64.zip.sha256)
codesign --verify --strict dist/OrbitDesk.app
```

测试使用临时文件。演示数据只用来检查界面，实际健康记录以设备采集结果为准。
