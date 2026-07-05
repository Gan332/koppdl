# KPop DL

A K-Pop music search and download desktop application with an iOS-inspired interface, built with Tauri v2 + Rust.

[中文文档](#中文文档)

## Features

- iOS-style UI — Large title navigation, search bar, tabs, rounded cards
- Multi-source search — Search across Melon, Genie, and Bugs Korean music platforms
- Source filtering — Filter results by platform
- One-click download — Download button with progress ring
- Download management — Dedicated downloads page with real-time progress
- Settings — Customize download directory

## Screenshots

```
┌─────────────────────────┐
│  9:41            ▮▮▮ 🔋  │  ← iOS status bar
│                         │
│  KPop DL                │  ← Large title
│  🔍 Search artist...    │  ← Search bar
│  [All] [Melon] [Genie]  │  ← Source filter
│                         │
│  ┌─── Melon ──── 20 ──┐ │
│  │ 🎵 Dynamite       ⬇│ │  ← Track card
│  │    BTS             │ │
│  │ 🎵 DDu-Du         ⬇│ │
│  │    BLACKPINK       │ │
│  └───────────────────┘ │
│                         │
│  🎵  ⬇️  ⚙️            │  ← Tab Bar
│  Search Downloads Set.  │
└─────────────────────────┘
```

## Installation

Download pre-built binaries from [GitHub Releases](https://github.com/your-repo/kpop-dl/releases):

| Platform | Format |
|----------|--------|
| Windows x64 | NSIS installer (.exe) |
| macOS ARM64 | DMG |
| Linux x64 | .deb |

## Development

### Prerequisites

1. **Rust** — Install from [rustup.rs](https://rustup.rs/)
2. **Tauri v2 dependencies** — Follow the [Tauri setup guide](https://v2.tauri.app/start/) for your platform
3. **Node.js** (optional, for development tools)

### Quick Start

```bash
# Clone the repository
git clone https://github.com/your-repo/kpop-dl.git
cd kpop-dl

# Install Tauri CLI
cargo install tauri-cli --version "^2"

# Run in development mode
cargo tauri dev
```

### Build for Production

```bash
# Build release binaries
cargo tauri build

# The output will be in src-tauri/target/release/bundle/
```

### Project Structure

```
kpop-dl/
├── frontend/           # iOS-style UI
│   ├── index.html     # App layout
│   ├── app.js         # UI logic & state
│   └── style.css      # iOS design system
├── src-tauri/         # Rust backend
│   └── src/
│       ├── lib.rs     # Tauri commands
│       ├── search_engine.rs  # Search orchestration
│       ├── melon.rs    # Melon scraper
│       ├── genie.rs   # Genie scraper
│       ├── bugs.rs    # Bugs scraper
│       ├── downloader.rs  # HTTP download
│       └── models.rs  # Data structures
└── README.md
```

## Known Issues

- Web scrapers may break if Melon/Genie/Bugs change their HTML structure
- Download URLs are scraped and may not always be valid
- No offline mode — requires internet connection

## Tech Stack

- **Frontend**: Vanilla HTML/CSS/JS (iOS Human Interface Guidelines)
- **Backend**: Rust + Tauri v2
- **HTTP**: reqwest + tokio async runtime
- **Scraping**: scraper crate + regex

## License

MIT

---

# 中文文档

K-Pop 音乐资源搜索与下载 GUI 工具，采用 iOS 风格界面设计，基于 Tauri v2 + Rust 构建。

## 功能

- iOS 风格 UI — 大标题导航、搜索栏、标签页、圆角卡片
- 多源搜索 — Melon / Genie / Bugs 三大韩国音乐平台
- 源过滤 — 可按平台筛选搜索结果
- 一键下载 — 带进度环的下载按钮
- 下载管理 — 独立下载页面，实时进度条
- 设置页 — 自定义下载目录

## 安装

从 [GitHub Releases](https://github.com/your-repo/kpop-dl/releases) 下载预编译版本：

| 平台 | 格式 |
|------|------|
| Windows x64 | NSIS 安装包 (.exe) |
| macOS ARM64 | DMG |
| Linux x64 | .deb |

## 本地开发

### 环境准备

1. **Rust** — 从 [rustup.rs](https://rustup.rs/) 安装
2. **Tauri v2 依赖** — 按照 [Tauri 设置指南](https://v2.tauri.app/start/) 安装平台依赖
3. **Node.js**（可选，用于开发工具）

### 快速开始

```bash
# 克隆仓库
git clone https://github.com/your-repo/kpop-dl.git
cd kpop-dl

# 安装 Tauri CLI
cargo install tauri-cli --version "^2"

# 开发模式运行
cargo tauri dev
```

### 生产构建

```bash
# 构建发布版本
cargo tauri build

# 输出在 src-tauri/target/release/bundle/
```

## 云端构建

GitHub Actions 自动构建（推送 main 或打 `v*` tag）：

打 tag 后自动发布 GitHub Release。

## 已知问题

- 网页爬虫可能因 Melon/Genie/Bugs 更改 HTML 结构而失效
- 下载链接来自爬取，可能无效
- 无离线模式 — 需要网络连接

## 技术栈

- **前端**: 纯 HTML/CSS/JS（iOS 设计语言）
- **后端**: Rust + Tauri v2
- **HTTP**: reqwest + tokio
- **解析**: scraper
