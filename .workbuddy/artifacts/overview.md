# SeedreamPlayground 交付总览

> 交付日期：2026-07-21 ｜ 团队：software-seedream-studio（齐活林/许清楚/高见远/寇豆码/严过关）
> 流程：标准 SOP（PRD → 架构 → 编码 → QA），四阶段全部通过

## TL;DR

基于火山引擎方舟 Doubao Seedream 5.0 API（pro / lite 双模型）的 Tauri 2.0 + Vue 3 桌面端图像生成客户端已完成开发：对话式生成记录、参数化生成（分辨率/比例/张数/组图）、参考图上传与复用、lite 流式输出、图片自动落盘、全屏灯箱预览、收藏过滤、耗时统计。71 个单元测试全部通过，构建全绿。

## 交付概览

| 项 | 结果 |
|---|---|
| 全局一致性审查 | IS_PASS: YES |
| vue-tsc --noEmit | 0 错误 |
| cargo check | 0 错误 0 警告 |
| vite build | 1705 modules，17.34s 成功 |
| 单元测试 | 71/71 通过（前端 vitest 43 + Rust cargo 28） |
| QA 路由判定 | NoOne（源码 0 Bug，无需返工） |
| 已知问题 | 0 |

## 需求覆盖

P0 全部 11 项（设置页 Key/目录、Rust 代理转发、模型切换、生成闭环、自动落盘、尺寸校验、错误处理）✅
P1 全部 11 项（参考图、组图四模式、张数滑块、流式 SSE、联网开关、灯箱、收藏、仅看收藏、加为参考图、重新编辑/重新生成/下载/删除、耗时统计）✅
P2 主要项（示例宫格、提示词指南外链、模型/日期过滤、历史持久化、API/下载耗时拆分）✅

## 文件清单

### 文档（docs/）
- `docs/PRD.md` — 产品需求文档（许清楚）
- `docs/Architecture.md` — 系统架构设计 + 任务分解（高见远）
- `docs/sequence-diagram.mermaid` / `docs/class-diagram.mermaid` — 时序图 / 类图

### 前端（src/，33 个文件）
- 数据层：`types/models.ts`、`types/events.ts`、`constants/models.ts`、`constants/prompts.ts`、`constants/storage.ts`、`utils/format.ts`、`utils/size.ts`、`utils/id.ts`、`services/validation.ts`、`services/tauri.ts`、`services/events.ts`、`stores/settings.ts`、`stores/records.ts`、`stores/ui.ts`
- 组件：`layout/TopBar.vue`、`layout/StatusBar.vue`、`chat/RecordList.vue`、`chat/RecordCard.vue`、`chat/ResultImageGrid.vue`、`chat/EmptyStateExamples.vue`、`chat/RefImageThumbs.vue`、`composer/PromptComposer.vue`、`composer/ParamCapsules.vue`、`composer/RefImageUploader.vue`、`composer/SendButton.vue`、`params/ParamsDrawer.vue`、`params/AspectRatioGrid.vue`、`params/SizeInputs.vue`、`settings/SettingsView.vue`、`lightbox/ImageLightbox.vue`
- 入口：`main.ts`、`App.vue`、`style.css`

### 后端（src-tauri/src/，9 个 Rust 模块）
`models.rs`、`error.rs`、`settings.rs`、`history.rs`、`downloader.rs`、`ark_api.rs`、`events.rs`、`commands.rs`、`lib.rs`

### 测试（QA 新增）
- `vitest.config.ts`、`src/utils/__tests__/size.test.ts`（17 例）、`src/utils/__tests__/format.test.ts`（6 例）、`src/services/__tests__/validation.test.ts`（15 例）、`src/constants/__tests__/prompts.test.ts`（5 例）
- Rust 模块内 `#[cfg(test)]`：ark_api 14 例、history 8 例、downloader 4 例（业务代码零改动）

### 配置
`package.json`、`vite.config.ts`、`tsconfig.json`、`tailwind.config.js`、`postcss.config.js`、`index.html`、`src-tauri/Cargo.toml`、`src-tauri/tauri.conf.json`、`src-tauri/capabilities/default.json`

## 用户下一步

1. **启动开发模式**：`npm run tauri dev`（需本机有 Rust 工具链，首次编译较慢）
2. **首次使用**：打开设置页填写火山方舟 API Key（[获取地址](https://console.volcengine.com/ark/region:ark+cn-beijing/apiKey)）并选择图片保存目录
3. **运行测试**：前端 `npm test`；后端 `cargo test --manifest-path src-tauri/Cargo.toml`
4. **打包发布**：`npm run tauri build` 生成桌面安装包
5. **注意**：生成图远程 URL 24 小时失效，应用已自动落盘到本地目录（`{saveDir}/YYYYMMDD/`），无需手动保存
