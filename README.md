# RepoSync

**Windows 与 macOS 双机多仓库智能同步中枢**（基于 Tauri 2 + Rust + React/TypeScript，遵循 Apple 设计体系与 `tech-orator` Git 治理规范）。

## 核心能力

- **全工作区一键体检**：并发递归扫描多工作区根目录下的所有 Git 仓库，非交互式执行 `git fetch --all --prune`，精准判定 9 类仓库健康状态（已同步、可快进、Squash 伪分叉、本地修改、本地领先、双端冲突风险、安全门禁拦截、第三方只读上游、仅本地）。
- **双机切换闭环（Arrive / Leave）**：
  - 切机到达（Arrive Mode）：Dry-Run 预览并一键安全快进所有工作区干净的落后仓库，自动消除 Squash Merge 伪分叉。
  - 切机离开（Leave Mode）：Dry-Run 预览所有待上云的自有仓库，一键按 `pre-commit -> GitHub PR (Squash & Merge) -> main & pre-commit 双分支对齐` 规范推送并合并。
- **全功能单仓 Git 控制台**：内置 Fetch、快进 Pull、暂存与提交、推送 `pre-commit`、创建 PR、Squash 合并 PR、双端对齐 `pre-commit`、分支切换与新建、Stash 暂存/恢复/删除、Diff 差异查看、提交历史、同步前本地回滚快照（`refs/sync-backup/*`）、一键安装治理钩子与匿名邮箱、打开文件夹/终端/GitHub。
- **全局 Skill 仓库一键安全更新**：自动扫描 `~/.gemini/config/skills`、`~/.gemini/antigravity/skills`、`~/.agents/skills` 与外置 Skill 目录（Windows `D:\office-tools\dev tool\external-skills` / macOS `~/external-skills`），穿透 NTFS Junction 与 macOS 符号链接溯源 `.git` 根仓库，支持 Dry-Run 预览、OpenSSL 安全快进拉取，并自动跳过含未提交修改的目录。
- **三模式自动检查机制**：支持自由组合**定时检查（每日时间点）**、**隔段时间自动检查（固定分钟周期）**、**电脑资源闲时自动检查（CPU 低于阈值且键鼠无操作空闲超时）**，并通过系统托盘与原生通知提醒。
- **一键开机自启动**：基于 `tauri-plugin-autostart` 在 Windows 注册表与 macOS LaunchAgent 间一键开启或取消托盘静默自启。

## 安全与治理铁律

1. 禁止直接推送 `main`，禁止 `--no-verify` 绕过钩子。
2. 提交前强制校验匿名邮箱（`*@users.noreply.github.com`）、拦截敏感凭证文件与超大文件（默认 50 MB 阈值），自动识别第三方只读上游防止误推。
3. 每次写操作前自动打 `refs/sync-backup/<timestamp>` 快照，不自动 `git reset --hard` 未确认修改。

## 开发与构建

### 环境要求

- Node.js 20+（配置国内镜像 `https://registry.npmmirror.com`）
- Rust stable（配置 `rsproxy-sparse` 镜像）
- Git 与 GitHub CLI（`gh auth login`）
- Windows 需 Visual Studio 2022 C++ Build Tools（可安装至 `D:\office-tools\dev tool\vs-build-tools`）；macOS 需 Xcode Command Line Tools（`xcode-select --install`）。

### 常用命令

```bash
# 安装前端依赖
npm install --registry=https://registry.npmmirror.com

# 前端类型检查与生产构建
npm run build

# 运行前端单元测试
npm test

# 运行 Rust 单元测试
cargo test --manifest-path src-tauri/Cargo.toml

# 启动 Tauri 2 桌面开发模式
npm run tauri dev

# 打包 Windows / macOS 安装包
npm run tauri build
```
