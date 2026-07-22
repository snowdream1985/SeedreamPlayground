# SeedreamPlayground 项目长期笔记

## 项目定位
Tauri 2.0 + Vue 3.5 + TypeScript 桌面应用：火山引擎方舟 Doubao Seedream 5.0（pro/lite）图像生成客户端。

## 技术栈约定
- 前端：Vue 3 Composition API + Pinia（settings/records/ui 三 store）+ Element Plus（unplugin 按需自动导入）+ Tailwind v3；**无 vue-router**（App.vue 用 currentView 切换主界面/设置页）
- 后端：Rust 单 crate 分模块（commands/ark_api/history/settings/downloader/events/models/error）；reqwest + tokio + futures-util 处理 HTTP/SSE；rfd 做目录选择
- **不引入** tauri-plugin-http/store/fs/dialog（用 reqwest/自管 JSON/rfd 替代）；仅保留 tauri-plugin-opener

## 核心架构约定
- API Key 只存 Rust 侧 `{app_data_dir}/settings.json`，前端仅见 hasApiKey 标记位，禁止回传
- 前端**禁止直连**方舟 API，全部经 Rust reqwest 转发
- 事件命名 `domain://action`（generation://started|progress|image_ready|image_failed|completed|failed|cancelled、settings://changed），前后端常量文件各定义一份，不得随意改
- 图片落盘规则：`{saveDir}/YYYYMMDD/{HHmmss}_{seq}.{ext}`（seq 从 1 开始）；拿到 URL 立即在 Rust 侧异步下载（24h 失效）
- 历史记录：`{app_data_dir}/records.json`，upsert 以 record.id 整体替换（幂等），300ms 防抖写
- record.id 直接复用 request_id（UUID）做事件路由
- 故事书/连环画 = sequential auto + 前端提示词前缀（src/constants/prompts.ts），提交时 sequentialMode 归一为 'auto'
- size 校验：pro 总像素 ∈[921600,4624220]、lite ∈[3686400,16777216]、宽高比 [1/16,16]；前端 utils/size.ts 单一事实源

## 用户偏好（本项目确认过）
- API Key 用户自填、保存目录用户自选、耗时仅显示在每条记录（不做独立统计面板）、需要收藏功能、UI 用 Element Plus + Tailwind
- 省略计费展示；删除记录不删本地文件；lite 默认开流式；pro 生成中 spinner+等待秒数

## 测试
- 前端：`npm test`（vitest，43 例）；后端：`cargo test --manifest-path src-tauri/Cargo.toml`（28 例）
- 启动：`npm run tauri dev`；打包：`npm run tauri build`
