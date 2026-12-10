# Capture One 多会话关键词管理器

[English](./README.md) · **简体中文**

在桌面上浏览多个 Capture One 会话的关键词。选中一个会话可查看它使用了哪些词，也可以搜索一个词，找到包含它的所有会话。应用对会话数据库、原片、侧车及其他 Capture One 文件一律**只读**。

## 浏览会话与关键词

1. 点击**选择照片目录**，选择一个会话文件夹，或选择包含多个会话的上级目录。
2. 在**按会话查看**中，沿左侧目录树选中会话。右侧显示不同关键词数、有关键词的照片数，以及每个词的关联照片数和占已标记照片的比例。
3. 在**按关键词查看**中，搜索并选中一个词。右侧列出包含该词的会话、各会话的完整路径和关联照片数。点击会话可跳回目录树，点击会话统计表中的词也可跳到该词的详情。
4. 在 Capture One 中更改关键词后，点击**重新扫描**即可刷新统计。

蓝色界面默认跟随系统外观。工具栏中的主题菜单可选择**跟随系统**、**浅色**或**深色**，应用会在当前设备上记住选择。

## 统计口径

- 关键词比较会去除首尾空格并忽略大小写。同一张照片重复使用一个词，该词的关联照片数只增加 1。
- 只收录带关键词的照片。没有关键词的会话在目录树中显示 0。同名会话按各自的目录路径区分。
- **占已标记照片**的分母是该会话中有关键词的照片数。例如，10 张已标记照片中有 6 张包含某个词，该词的占比就是 60%。一张照片可以计入多个词的统计。

## 扫描与本地数据

扫描器通过 `.cosessiondb` 文件识别会话，在各照片目录的 `CaptureOne/Settings*` 下读取 `.cos` 侧车。多版 Settings 共存时，逐张照片选择数字版本最高的侧车。

重新扫描时，会话、侧车路径、文件大小和修改时间均匹配的记录可以复用。单个侧车读取或解析失败时，扫描摘要会显示失败数，已有照片保留上次读到的关键词。取消扫描或目录遍历失败时，保留上一份已提交的索引。

关键词索引、最近扫描的路径和恢复快照保存在用户主目录的 `.photo-manager/` 中。每次成功扫描会提交一份完整快照，并保留上一代用于恢复。旧版 JSON 库会在首次读取时转换。若旧版库中的同名照片记录曾被覆盖，可重新扫描来源目录以找回这些记录。统计始终使用来源关键词，旧版本的本地编辑记录仅随快照保留。

点击**清除本地数据**并确认后，应用会移除当前设备上的索引、最近路径、快照和历史编辑记录。清理范围仅限本应用的词库数据。

## 下载与发布

在 [GitHub Releases](https://github.com/LHR-lhr/CaptureOne-Session-Keywords-Manager/releases) 下载 Windows x64 的 `.exe` 安装包或支持 Apple Silicon 和 Intel 的 macOS 通用版 `.dmg`。Windows 安装包没有发行者签名，macOS 应用使用临时签名（ad hoc），首次打开时系统可能要求确认。

每次推送到 `main` 发布一个版本，首次为 **`v0.1.0-beta`**。同一次推送包含多个提交时取最高升级级别。

| 提交信息 | 版本变化 |
| --- | --- |
| `fix:`、`docs:`、`ci:` 或其他普通改动 | 修订号加一，例如 `v0.1.0-beta` → `v0.1.1-beta` |
| `feat:` 或 `feat(范围):` | 次版本号加一，例如 `v0.1.1-beta` → `v0.2.0-beta` |
| 类型后带 `!` 或正文含以 `BREAKING CHANGE:` 开头的行 | 在 `0.x` 升次版本，进入稳定版后升主版本 |
| 维护者使用完整提交标题 `release: 1.0.0` | 从 Beta 进入首个稳定版 `v1.0.0` |

所有 `0.x` 版本都带 `-beta` 并标记为 GitHub 预发布。Actions 在构建时将版本写入前端、Rust 和 Tauri 配置。两个平台的测试和打包都成功后，发布任务在本次推送的提交上打 tag，上传两个安装包，再公开 Release。失败后可在 Actions 重跑原任务并沿用相同版本。

## 开发

项目使用 Rust 和 Tauri 2，前端使用 React 和 TypeScript。运行下列命令需要 Node.js 22.12 或更高版本、pnpm、Rust 和 Cargo，以及当前平台构建 Tauri 2 应用所需的原生开发环境。所有命令均在项目根目录执行。

```sh
pnpm install --frozen-lockfile
pnpm tauri dev
```

`pnpm build` 检查 TypeScript 并打包前端，`pnpm tauri build` 构建当前平台的桌面应用。

## 验证

```sh
node --experimental-strip-types --test tests/library-index.test.mjs
cargo test --locked --manifest-path src-tauri/Cargo.toml
cargo clippy --locked --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
```

前端测试覆盖目录层级和关键词反查。Rust 回归测试和性能测试在临时目录中使用合成会话。扫描与 XML 解析位于 [services](./src-tauri/src/services/)，快照持久化位于 [storage](./src-tauri/src/storage/)，[state](./src-tauri/src/state/) 负责串行提交更新并提供只读查询。

下面的性能测试会测量 10,000 个合成侧车文件的首次扫描和重新扫描耗时。

```sh
cargo test --release --locked --manifest-path src-tauri/Cargo.toml --lib measure_ten_thousand_sidecars -- --ignored --nocapture
```

macOS 另提供只读卷测试。下面的命令以只读方式挂载合成磁盘镜像，验证扫描、关键词统计、重启和清除本地数据，然后卸载镜像。

```sh
cargo test --locked --manifest-path src-tauri/Cargo.toml --lib session_on_read_only_macos_volume -- --ignored
```
