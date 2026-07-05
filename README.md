# KPop DL

K-Pop 音乐资源搜索与下载 GUI 工具，采用 iOS 风格界面设计，基于 Tauri v2 + Rust 构建。

## 功能

- iOS 风格 UI — 大标题导航、搜索栏、标签页、圆角卡片
- 多源搜索 — Melon / Genie / Bugs 三大韩国音乐平台
- 源过滤 — 可按平台筛选搜索结果
- 一键下载 — 带进度环的下载按钮
- 下载管理 — 独立下载页面，实时进度条
- 设置页 — 自定义下载目录

## 界面预览

```
┌─────────────────────────┐
│  9:41            ▮▮▮ 🔋  │  ← iOS 状态栏
│                         │
│  KPop DL                │  ← 大标题
│  🔍 Search artist...    │  ← 搜索栏
│  [All] [Melon] [Genie]  │  ← 源过滤
│                         │
│  ┌─── Melon ──── 20 ──┐ │
│  │ 🎵 Dynamite       ⬇│ │  ← 曲目卡片
│  │    BTS             │ │
│  │ 🎵 DDu-Du         ⬇│ │
│  │    BLACKPINK       │ │
│  └───────────────────┘ │
│                         │
│  🎵  ⬇️  ⚙️            │  ← Tab Bar
│  Search Downloads Set.  │
└─────────────────────────┘
```

## 云端构建

GitHub Actions 自动构建（推送 main 或打 `v*` tag）：

| 平台 | 产物 |
|------|------|
| Windows x64 | NSIS 安装包 (.exe) |
| macOS ARM64 | DMG |
| Linux x64 | .deb |

打 tag 后自动发布 GitHub Release。

## 本地开发

需要 Rust + Tauri v2 依赖：

```bash
cargo install tauri-cli --version "^2"
cargo tauri dev
```

## 技术栈

- **前端**: 纯 HTML/CSS/JS（iOS 设计语言）
- **后端**: Rust + Tauri v2
- **HTTP**: reqwest + tokio
- **解析**: scraper
