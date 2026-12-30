# OrbitDesk

面向 Apple 芯片 Mac 的本地训练日志和 NOMAD 表盘工作室。Rust 实现数据读取、训练统计、文件交换和 MCP 工具，AppKit 管理窗口及文件对话框，系统 WebKit 负责交互和表盘渲染。

[下载 macOS 版](https://github.com/lippchan-cloud/orbitdesk/releases/latest) · [原版功能对照](docs/features.md) · [使用与测试](docs/guide.md)

![训练总览，使用演示数据](docs/demo-home.png)

## 开始使用

1. 在 Releases 下载 `OrbitDesk-macOS-arm64.zip`，解压后将应用放入「应用程序」。发布包使用本机临时签名，尚未通过 Apple 公证。若系统限制打开，请使用下方源码构建流程。
2. 如果这台 Mac 已有 C-LINK，应用会只读查询本地运动、健康、手表快照和工程列表。点击右上角「刷新」可重新读取。无需输入 COROS 登录信息。
3. 在「表盘工作室」搜索表盘，拖动时、分、秒、心率或月日数字，也可以调整大小和显示状态。通过模拟控件检查天气、电量和运动进度。
4. 使用「保存副本」留在 OrbitDesk。兼容的 NOMAD 工程还可以点「另存到 C-LINK」，确认名称后新增一个独立工程。此操作需要原工作室已有对应模板。
5. 只有在实际安装到手表后，才能确认真机配色、动画帧率和待机刷新。软件预览使用模拟数据。

![表盘编辑器，使用内置潮汐线模板](docs/demo-editor.png)

## 构建

需要 macOS、Xcode 命令行工具和稳定版 Rust。发布版目标为 macOS 13 及以上的 Apple 芯片 Mac。构建后运行不依赖 Node、Electron 或本地 HTTP 服务。

```sh
cargo test --locked
cargo run --locked -- --demo
./scripts/package.sh
```

应用和带校验文件的 ZIP 会生成在 `dist/`。开发者可运行 `cargo run --locked -- --check` 查看兼容性计数。

## 数据边界

- 训练记录、体征和手表状态来自本机 C-LINK 缓存。不会上传运动、路线或表盘。没有数据时，可使用内置模板、计划和 GPX 功能。
- 所有新建计划、笔记、收藏、路线及本地表盘副本都保存在 `~/Library/Application Support/OrbitDesk/`。此目录可单独备份。
- 只有确认「另存到 C-LINK」才会往兼容工程库新增目录。应用不覆盖原工程，不修改原客户端的训练数据库。
- CSV、GPX、JSON 和 PNG 可能包含个人信息或设计素材。请在分享前检查。仓库里的图片使用内置演示数据。
- 本项目是独立的兼容实现，与 COROS 及 CorosLink 无隶属关系。未包含上游应用程序、固件、模板或用户工程。
