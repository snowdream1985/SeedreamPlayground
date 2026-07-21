# AssistantManager 系统架构设计与任务分解

> 版本：v1.0 ｜ 作者：Bob（架构师）｜ 状态：已评审待编码
> 输入：PRD v1.0（`docs/PRD.md`）+ 主理人裁决（见 §9 待明确事项）
> 目标读者：工程师（按本文档 §7 任务列表批量编码）

---

## Part A：系统设计

### 1. 实现方案与框架选型

#### 1.1 核心技术挑战与对策

| # | 挑战 | 对策 |
|---|------|------|
| C1 | **前端禁止直连方舟 API，密钥不出渲染进程** | 所有 HTTP 调用下沉到 Rust 侧 `reqwest`，前端仅通过 `invoke` / 事件与后端交互。API Key 存于 `app_data_dir/settings.json`，永不回传给前端（仅回传脱敏标记位） |
| C2 | **lite 模型 SSE 流式转发**（`stream=true` 时方舟返回 `text/event-stream`，事件类型 `partial_succeeded` / `partial_failed` / `completed`） | Rust 侧用 `reqwest` + `futures-util` 按行解析 SSE，边收边通过 `app_handle.emit` 推给前端。每条流式任务用 `request_id`（UUID）作事件 topic，前端按需订阅/取消订阅 |
| C3 | **生成图 URL 24h 失效，必须立即下载落盘** | 拿到 URL（非流式响应或流式 `partial_succeeded` 事件）后**在 Rust 侧立即异步下载**，不依赖前端触发。下载完成后再 `emit` 一个 `image_downloaded` 事件携带 `localPath`，前端用 `convertFileSrc` 显示本地文件 |
| C4 | **双模型能力差异约束**（组图/流式/联网/参考图上限/分辨率档位） | 单一事实源：前端 `src/constants/models.ts` 导出 `MODEL_CAPS` 映射表；UI 层（参数面板/校验器）与提交前 `buildRequest` 均消费同一份常量。Rust 侧仅做最终参数兜底校验 |
| C5 | **历史记录持久化**（含收藏状态、耗时、参数快照） | 单 JSON 文件：`app_data_dir/records.json`。读写由 Rust 侧 `history.rs` 模块统一管理（防抖写入 + 启动时加载）；前端通过命令 `list_records` / `upsert_record` / `delete_record` 操作，不直接读写文件 |
| C6 | **单窗口三段式布局**（顶栏 / 对话列表 / 底部输入区）+ 右侧参数抽屉 + 设置页 | Vue 3 单页应用，无路由库（`vue-router` 不引入）：用 `App.vue` 内 `currentView` 状态切换「主界面 / 设置页」两个根组件。参数抽屉用 Element Plus `el-drawer` |
| C7 | **Tauri 2.0 插件取舍** | 仅保留现有 `tauri-plugin-opener`（打开保存目录/官方文档外链）；**不引入** `tauri-plugin-http`（能力不足以做 SSE 流式 + 细粒度控制，直接用 `reqwest`）、**不引入** `tauri-plugin-store`（设置项字段少，自己读写 JSON 更直接）、**不引入** `tauri-plugin-fs`/`dialog`（目录选择用 Rust 侧 `rfd`，文件读写用 `tokio::fs`） |

#### 1.2 技术栈总览

| 层 | 选型 | 说明 |
|---|------|------|
| 前端框架 | Vue 3.5 Composition API + `<script setup>` + TypeScript | 脚手架已有 |
| 状态管理 | **Pinia**（新增） | 3 个 store：`useSettingsStore` / `useRecordsStore` / `useUiStore`，替代 provide/inject，便于跨组件共享与持久化联动 |
| UI 组件库 | Element Plus（新增，按需自动导入 `unplugin-vue-components` + `unplugin-auto-import`） | 抽屉/滑块/开关/对话框/消息提示等 |
| CSS 方案 | Tailwind CSS v3（新增，PostCSS 集成） | 布局与间距为主；Element Plus 负责组件皮肤，二者职责不重叠 |
| Tauri 后端 | Rust，单 crate（现有 `assistantmanager_lib`），分模块：`commands.rs` / `ark_api.rs` / `history.rs` / `settings.rs` / `events.rs` | 无插件化抽象、无多 crate |
| HTTP/SSE | `reqwest`（rustls-tls，stream feature） + `futures-util` + `tokio` | Rust 侧统一处理非流式 JSON 与流式 SSE |
| 文件对话框 | `rfd` crate（Rust 原生目录选择器） | 避免引入 `tauri-plugin-dialog` |
| 序列化 | `serde` + `serde_json` | 已有 |

#### 1.3 架构模式

- **前端**：分层组件 + Pinia store。组件只负责渲染与事件转发；所有 `invoke` 调用封装在 `src/services/tauri.ts`，组件不直接 `invoke`。
- **后端**：命令层（`commands.rs`，薄）→ 服务层（`ark_api.rs` 调 API、`history.rs` 管记录、`settings.rs` 管配置）→ 基础设施（`reqwest::Client` 单例、`app_data_dir` 路径解析）。
- **数据流**：单向。UI 事件 → store action → `services/tauri.ts` → Rust command → Rust 服务 →（SSE/下载完成）`emit` 事件 → `services/events.ts` 监听 → store mutation → UI 更新。

---

### 2. 文件列表

> 相对项目根 `D:\Projects\AssistantManager\`。**加粗**为新建文件，其余为修改。

#### 2.1 前端 `src/`

```
src/
├── main.ts                              # 修改：注册 Pinia、ElementPlus 自动导入样式入口
├── App.vue                              # 重写：根布局，currentView 切换 Main/Settings
├── vite-env.d.ts                        # 保持
├── style.css                            # 新建：Tailwind 指令 + 全局基础样式 + Element Plus 主题微调
├── tailwind.config.js                   # 新建
├── postcss.config.js                    # 新建
│
├── types/
│   ├── models.ts                        # 新建：所有 TS 类型与枚举（见 §3.1）
│   └── events.ts                        # 新建：Tauri 事件 payload 类型 + 事件名常量
│
├── constants/
│   ├── models.ts                        # 新建：MODEL_CAPS（双模型能力表）、SIZE_TIERS、ASPECT_RATIOS、SIZE_PRESETS
│   ├── prompts.ts                       # 新建：故事书/连环画提示词前缀模板、示例宫格数据
│   └── storage.ts                       # 新建：事件名、localStorage key 常量（与 Rust 侧 events.rs 对齐）
│
├── stores/
│   ├── settings.ts                      # 新建：useSettingsStore（apiKey 存在标记、saveDir、defaultStream、defaultFormat）
│   ├── records.ts                       # 新建：useRecordsStore（记录列表、收藏过滤、模型/日期过滤、滚动加载分页）
│   └── ui.ts                            # 新建：useUiStore（当前视图、参数抽屉开关、输入区草稿、参考图列表、灯箱状态）
│
├── services/
│   ├── tauri.ts                         # 新建：所有 invoke 封装（generate、cancel、list_records、upsert_record、delete_record、get_settings、save_settings、pick_directory、validate_api_key、download_image、open_path、open_url）
│   ├── events.ts                        # 新建：listen 封装（订阅 generation 进度/SSE/下载完成事件，自动注销）
│   └── validation.ts                    # 新建：尺寸/比例/参考图/张数即时校验（消费 MODEL_CAPS）
│
├── utils/
│   ├── format.ts                        # 新建：时间格式化、耗时格式化（秒，一位小数）、文件大小格式化
│   ├── size.ts                          # 新建：比例→W×H 映射、像素/宽高比校验数学函数
│   └── id.ts                            # 新建：UUID 生成（前端临时 request_id）
│
├── components/
│   ├── layout/
│   │   ├── TopBar.vue                   # 新建：Logo、模型切换、模型参数按钮、收藏过滤、模型/日期筛选、设置入口
│   │   └── StatusBar.vue                # 新建：页脚备案/免责文案（静态）
│   ├── chat/
│   │   ├── RecordList.vue               # 新建：对话列表容器（滚动加载、空态示例宫格）
│   │   ├── RecordCard.vue               # 新建：单条生成记录卡片（时间/提示词/参数标签/参考图/结果图/操作行/耗时）
│   │   ├── ResultImageGrid.vue          # 新建：结果图横排栅格（含单图悬浮操作组、流式占位）
│   │   ├── EmptyStateExamples.vue       # 新建：P2-1 示例宫格（可折叠、点击回填）
│   │   └── RefImageThumbs.vue           # 新建：参考图缩略图组（记录卡片内 + 输入区复用）
│   ├── composer/
│   │   ├── PromptComposer.vue           # 新建：底部输入区容器（文本框、图片按钮、发送、参数胶囊条）
│   │   ├── ParamCapsules.vue            # 新建：「生成组图▾」「2K|9:16▾」「2张▾」三胶囊 + 各自浮层
│   │   ├── RefImageUploader.vue         # 新建：参考图选择/粘贴/拖拽、张数与大小校验、单张移除
│   │   └── SendButton.vue               # 新建：发送/取消按钮（生成中变取消）
│   ├── params/
│   │   ├── ParamsDrawer.vue             # 新建：右侧参数抽屉（组图分段、分辨率、比例宫格、W/H 输入、张数滑块、联网开关、格式分段）
│   │   ├── AspectRatioGrid.vue          # 新建：3×3 比例宫格（智能/1:1/.../21:9）
│   │   └── SizeInputs.vue               # 新建：W/H 输入 + 联动锁定 + 即时校验错误提示
│   ├── lightbox/
│   │   └── ImageLightbox.vue            # 新建：全屏预览（左右切换、键盘 ←→/ESC、收藏、下载、删除、添加为参考图）
│   └── settings/
│       └── SettingsView.vue             # 新建：设置页（API Key、保存目录、默认流式、默认格式、校验按钮）
│
└── assets/                              # 保持（示例图可放 assets/examples/）
```

#### 2.2 Tauri 后端 `src-tauri/`

```
src-tauri/
├── Cargo.toml                           # 修改：新增 reqwest/tokio/futures-util/rfd/uuid/chrono/anyhow/thiserror 等
├── tauri.conf.json                      # 修改：窗口 1280×800、标题、禁止多窗口（单例由前端约定）
├── capabilities/
│   └── default.json                     # 修改：追加 opener 权限范围（允许打开目录与 URL）
└── src/
    ├── main.rs                          # 保持（仅调用 lib::run）
    ├── lib.rs                           # 修改：注册所有 commands、初始化 app_state（reqwest client、设置加载、历史加载）
    ├── commands.rs                      # 新建：#[tauri::command] 全部入口（见 §3.2）
    ├── ark_api.rs                       # 新建：方舟 API 客户端（非流式 generate、流式 generate_stream、SSE 行解析、错误映射）
    ├── history.rs                       # 新建：records.json 读写（加载、追加、更新、删除、防抖保存）
    ├── settings.rs                      # 新建：settings.json 读写、API Key 校验调用
    ├── downloader.rs                    # 新建：按 URL 下载图片到 saveDir/YYYYMMDD/时间戳_序号.ext，失败重试（指数退避 3 次）
    ├── events.rs                        # 新建：事件名常量与 emit 辅助函数（与前端 constants/storage.ts 对齐）
    ├── models.rs                        # 新建：Rust 侧数据结构（GenerationRecord/Settings/ArkRequest/ArkResponse/SseEvent）
    └── error.rs                         # 新建：统一错误类型 AppError（thiserror），序列化为 {code, message} 给前端
```

#### 2.3 项目根配置

```
├── package.json                         # 修改：新增 vue/element-plus/tailwind/pinia 等依赖
├── tsconfig.json                        # 修改：paths 别名 @/ → src/
└── index.html                           # 修改：<title> 与根字体
```

---

### 3. 数据结构与接口

#### 3.1 TypeScript 类型定义（`src/types/models.ts` 摘要）

```typescript
// ===== 模型与能力 =====
export type ModelId = 'doubao-seedream-5-0-pro' | 'doubao-seedream-5-0-lite';

export interface ModelCaps {
  id: ModelId;
  label: string;                          // 显示名
  sizeTiers: SizeTier[];                  // pro: ['1K','2K']; lite: ['2K','3K','4K']
  defaultTier: SizeTier;
  pixelRange: [number, number];           // 总像素闭区间
  maxRefImages: number;                   // pro 10 / lite 14
  supportsSequential: boolean;            // 组图：仅 lite
  supportsStream: boolean;                // 流式：仅 lite
  supportsWebSearch: boolean;             // 联网：仅 lite
}

export type SizeTier = '1K' | '2K' | '3K' | '4K';

export type AspectRatio =
  | 'auto' | '1:1' | '3:4' | '4:3' | '16:9'
  | '9:16' | '2:3' | '3:2' | '21:9';

// ===== 生成参数（提交给 Rust 的请求载荷）=====
export type SequentialMode = 'off' | 'auto' | 'storybook' | 'comic';

export interface GenerateParams {
  model: ModelId;
  prompt: string;
  refImages: string[];                    // 本地绝对路径数组
  sequentialMode: SequentialMode;         // storybook/comic 在前端拼前缀后按 auto 提交
  sizeTier: SizeTier;                     // 档位模式（与 explicitSize 互斥）
  explicitSize: { width: number; height: number } | null;
  aspectRatio: AspectRatio;               // 仅用于 UI 与自动映射
  maxImages: number;                      // 1–15，仅 lite 组图
  stream: boolean;                        // 仅 lite
  webSearch: boolean;                     // 仅 lite
  outputFormat: 'jpeg' | 'png';           // 下载落盘扩展名依据
}

// ===== 生成记录（持久化实体）=====
export type ImageStatus = 'pending' | 'downloading' | 'ok' | 'failed';

export interface ResultImage {
  id: string;                             // 记录内唯一
  url: string | null;                     // 远程 URL（24h 失效）
  localPath: string | null;               // 落盘绝对路径
  status: ImageStatus;
  favorite: boolean;
  width: number | null;
  height: number | null;
  error: string | null;                   // 单图失败原因（partial_failed）
}

export interface GenerationRecord {
  id: string;                             // UUID
  createdAt: number;                      // epoch ms
  model: ModelId;
  prompt: string;                         // 用户原始输入（不含模板前缀）
  finalPrompt: string;                    // 实际提交（含故事书/连环画前缀）
  params: GenerateParams;
  refImages: string[];                    // 本地路径快照
  results: ResultImage[];
  elapsedMs: number | null;               // 全部图下载完成的总耗时
  apiElapsedMs: number | null;            // P2-6：API 返回耗时
  downloadElapsedMs: number | null;       // P2-6：下载耗时
  status: 'generating' | 'done' | 'partial_failed' | 'failed' | 'cancelled';
  error: { code: string; message: string } | null;
}

// ===== 设置 =====
export interface AppSettings {
  hasApiKey: boolean;                     // 前端只见标记位
  saveDir: string | null;
  defaultStream: boolean;                 // lite 流式默认开
  defaultFormat: 'jpeg' | 'png';
}

// Rust 侧内部使用、不回传前端：{ apiKey: string, saveDir, defaultStream, defaultFormat }
```

#### 3.2 Rust 命令签名（`src-tauri/src/commands.rs`）

```rust
// ===== 设置 =====
#[tauri::command] async fn get_settings(state) -> Result<AppSettingsDto, AppError>
#[tauri::command] async fn save_settings(state, input: SaveSettingsInput) -> Result<AppSettingsDto, AppError>
#[tauri::command] async fn validate_api_key(state, api_key: String) -> Result<bool, AppError>
#[tauri::command] async fn pick_directory(app: AppHandle) -> Result<Option<String>, AppError>

// ===== 生成 =====
/// 非流式生成（pro，或 lite 关闭流式）。返回 request_id，结果通过事件推送。
#[tauri::command] async fn generate(app: AppHandle, state, params: GenerateParamsDto) -> Result<String, AppError>

/// 流式生成（仅 lite）。返回 request_id，SSE 事件通过 emit 推送。
#[tauri::command] async fn generate_stream(app: AppHandle, state, params: GenerateParamsDto) -> Result<String, AppError>

/// 取消进行中的生成（按 request_id 中断 tokio task）。
#[tauri::command] async fn cancel_generate(state, request_id: String) -> Result<(), AppError>

// ===== 历史记录 =====
#[tauri::command] async fn list_records(state, offset: usize, limit: usize,
    filter: RecordFilterDto) -> Result<Vec<GenerationRecord>, AppError>
#[tauri::command] async fn upsert_record(state, record: GenerationRecord) -> Result<(), AppError>
#[tauri::command] async fn delete_record(state, record_id: String) -> Result<(), AppError>  // 不删本地文件
#[tauri::command] async fn toggle_favorite(state, record_id: String, image_id: String,
    favorite: bool) -> Result<(), AppError>

// ===== 图片工具 =====
#[tauri::command] async fn download_image(state, record_id: String, image_id: String)
    -> Result<String, AppError>      // 手动重新下载，返回 localPath
#[tauri::command] async fn pick_ref_images(app: AppHandle) -> Result<Vec<String>, AppError> // 多选图片
#[tauri::command] async fn open_path(state, path: String) -> Result<(), AppError>           // 打开保存目录
#[tauri::command] async fn open_url(url: String) -> Result<(), AppError>                    // 外链（提示词指南）
```

#### 3.3 Tauri 事件（Rust → 前端，`src-tauri/src/events.rs` 与 `src/constants/storage.ts` 对齐）

| 事件名 | Payload | 触发时机 |
|---|---|---|
| `generation://started` | `{ requestId, record: GenerationRecord }` | 命令受理后、调 API 前（占位记录入库） |
| `generation://progress` | `{ requestId, recordId, image: ResultImage }` | SSE `partial_succeeded`：单图拿到 URL，开始下载 |
| `generation://image_ready` | `{ requestId, recordId, imageId, localPath, width, height }` | 单图下载落盘完成 |
| `generation://image_failed` | `{ requestId, recordId, imageId, error }` | SSE `partial_failed` 或下载重试耗尽 |
| `generation://completed` | `{ requestId, record: GenerationRecord }` | 非流式全部下载完成，或 SSE `completed` 且所有下载收尾 |
| `generation://failed` | `{ requestId, recordId, error: {code, message} }` | API 层失败（鉴权/审核/参数/500） |
| `generation://cancelled` | `{ requestId, recordId }` | 用户取消成功 |
| `settings://changed` | `AppSettings` | 设置保存成功后广播 |

> **事件名硬约定**：统一 `domain://action` 格式，前后端常量文件各定义一份，工程师不得随意修改。

#### 3.4 Mermaid 类图（核心数据模型 + 服务）

```mermaid
classDiagram
    class ModelId {
        <<enumeration>>
        PRO
        LITE
    }
    class ModelCaps {
        +ModelId id
        +string label
        +SizeTier[] sizeTiers
        +[number,number] pixelRange
        +number maxRefImages
        +boolean supportsSequential
        +boolean supportsStream
        +boolean supportsWebSearch
    }
    class GenerateParams {
        +ModelId model
        +string prompt
        +string[] refImages
        +SequentialMode sequentialMode
        +SizeTier sizeTier
        +ExplicitSize|null explicitSize
        +AspectRatio aspectRatio
        +number maxImages
        +boolean stream
        +boolean webSearch
        +string outputFormat
    }
    class ResultImage {
        +string id
        +string|null url
        +string|null localPath
        +ImageStatus status
        +boolean favorite
        +number|null width
        +number|null height
        +string|null error
    }
    class GenerationRecord {
        +string id
        +number createdAt
        +ModelId model
        +string prompt
        +string finalPrompt
        +GenerateParams params
        +string[] refImages
        +ResultImage[] results
        +number|null elapsedMs
        +RecordStatus status
        +AppError|null error
    }
    class AppSettings {
        +boolean hasApiKey
        +string|null saveDir
        +boolean defaultStream
        +string defaultFormat
    }

    class SettingsStore {
        +AppSettings settings
        +load()
        +save(input)
        +validateKey(key)
    }
    class RecordsStore {
        +GenerationRecord[] records
        +boolean onlyFavorites
        +ModelId|null modelFilter
        +loadMore()
        +applyEvent(payload)
        +toggleFavorite(recordId, imageId)
        +remove(recordId)
    }
    class UiStore {
        +'main'|'settings' currentView
        +boolean drawerOpen
        +GenerateParams draft
        +string[] draftRefImages
        +LightboxState|null lightbox
    }

    class TauriService {
        <<service>>
        +generate(params) Promise~string~
        +generateStream(params) Promise~string~
        +listRecords(offset, limit, filter)
        +upsertRecord(record)
        +toggleFavorite(...)
        +downloadImage(recordId, imageId)
    }
    class EventService {
        <<service>>
        +subscribe(requestId, handlers)
        +unsubscribe(requestId)
    }

    class ArkApiClient {
        <<rust>>
        +generate(params) Result~ArkResponse~
        +generateStream(params, onEvent) Result~()~
    }
    class HistoryRepo {
        <<rust>>
        +load() Vec~GenerationRecord~
        +upsert(record)
        +delete(id)
        +toggleFavorite(...)
    }
    class SettingsRepo {
        <<rust>>
        +load() Settings
        +save(settings)
    }
    class Downloader {
        <<rust>>
        +download(url, saveDir, format) Result~LocalImage~
    }

    ModelCaps --> ModelId
    GenerateParams --> ModelId
    GenerationRecord --> GenerateParams
    GenerationRecord --> ResultImage
    SettingsStore --> TauriService
    RecordsStore --> TauriService
    RecordsStore --> EventService
    UiStore --> TauriService
    TauriService ..> ArkApiClient : invoke
    TauriService ..> HistoryRepo : invoke
    TauriService ..> SettingsRepo : invoke
    EventService ..> ArkApiClient : emit/listen
    ArkApiClient --> Downloader : on URL ready
```

---

### 4. 程序调用流程

#### 4.1 非流式生成链路（pro，或 lite 关流式）

```mermaid
sequenceDiagram
    autonumber
    participant U as 用户
    participant C as PromptComposer
    participant RS as RecordsStore
    participant TS as TauriService
    participant CMD as commands.rs
    participant API as ark_api.rs
    participant DL as downloader.rs
    participant H as history.rs
    participant ARK as 方舟 API

    U->>C: 输入提示词 + 参数 + 点击发送
    C->>C: validation.ts 即时校验（尺寸/比例/参考图）
    C->>RS: dispatch generate(params)
    RS->>TS: generate(params)
    TS->>CMD: invoke("generate", params)
    CMD->>CMD: 生成 request_id，构造占位 Record
    CMD->>H: upsert(占位 Record, status=generating)
    CMD-->>U: emit generation://started
    CMD->>API: generate(params) [异步 tokio task]
    API->>ARK: POST /images/generations (stream=false)
    ARK-->>API: 200 { data: [{url}, ...] }
    API->>DL: 逐张 download(url, saveDir/YYYYMMDD/)
    DL-->>CMD: localPath / 重试3次后 failed
    CMD-->>U: emit generation://image_ready (每张)
    CMD->>H: upsert(更新 results + elapsedMs, status=done)
    CMD-->>U: emit generation://completed (完整 Record)
    U->>RS: EventService 监听 → 更新 records
    RS-->>C: 响应式渲染结果图
```

#### 4.2 流式生成链路（仅 lite）

```mermaid
sequenceDiagram
    autonumber
    participant U as 用户
    participant C as PromptComposer
    participant RS as RecordsStore
    participant TS as TauriService
    participant CMD as commands.rs
    participant API as ark_api.rs
    participant DL as downloader.rs
    participant H as history.rs
    participant ARK as 方舟 API (SSE)

    U->>C: 输入提示词 + 开启流式 + 点击发送
    C->>RS: dispatch generateStream(params)
    RS->>TS: generateStream(params)
    TS->>CMD: invoke("generate_stream", params)
    CMD->>H: upsert(占位 Record, status=generating)
    CMD-->>U: emit generation://started
    CMD->>API: generate_stream(params, onEvent)
    API->>ARK: POST /images/generations (stream=true)
    ARK-->>API: SSE: partial_succeeded {url, index}
    API-->>U: emit generation://progress (单图 URL)
    API->>DL: 立即下载该图
    DL-->>CMD: localPath
    CMD-->>U: emit generation://image_ready
    loop 每张图
        ARK-->>API: partial_succeeded / partial_failed
        API-->>U: 对应 progress / image_failed 事件
    end
    ARK-->>API: SSE: completed {usage}
    API->>H: upsert(汇总 Record + apiElapsedMs + downloadElapsedMs)
    CMD-->>U: emit generation://completed
    U->>RS: EventService 逐事件更新 records
    RS-->>C: 流式逐张渲染
```

#### 4.3 关键时序约束

- **下载即触发**：`ark_api.rs` 在拿到任何 URL 的同一事件循环内调用 `downloader`，不等待全部图返回。
- **占位先行**：`generation://started` 在调 API 前发出，前端立即在对话列表插入「生成中」卡片，保证 UI 反馈 < 100ms。
- **取消传播**：`cancel_generate` 通过 `tokio::task::AbortHandle` 中断；已下载的图片保留，Record 状态置 `cancelled`。
- **幂等写历史**：所有 `upsert_record` 以 `record.id` 为键整体替换，事件乱序到达也不会产生重复记录。

---

### 5. 待明确事项（架构层假设）

| # | 假设 | 说明 |
|---|------|------|
| A1 | API Key 校验接口 | 用 `POST /images/generations` 发一个最小请求（`size=1K, prompt="test", max_images=1`）按返回码判定；不引入额外鉴权端点 |
| A2 | 示例宫格图片资源 | 由工程师在 `src/assets/examples/` 放置 6 张内置示例图（可用占位图），点击仅回填提示词与参数，不携带参考图 |
| A3 | 流式事件与记录更新 | 前端收到 `image_ready` 即把对应 `ResultImage.localPath` 填入；`completed` 携带的完整 Record 为最终事实源，整体覆盖本地副本 |
| A4 | 单窗口 | `tauri.conf.json` 仅一个 `main` 窗口，设置页为前端视图切换而非新窗口 |
| A5 | 滚动加载 | `list_records` 按 `offset/limit` 分页（默认 20 条/页），前端 `RecordList` 触底加载 |

---

## Part B：任务分解

### 6. 依赖包列表

#### 6.1 npm（`package.json` 新增）

```jsonc
{
  "dependencies": {
    "pinia": "^2.2.6",
    "element-plus": "^2.8.8",
    "@element-plus/icons-vue": "^2.3.1",
    "@tauri-apps/api": "^2"          // 已有
  },
  "devDependencies": {
    "tailwindcss": "^3.4.14",
    "postcss": "^8.4.47",
    "autoprefixer": "^10.4.20",
    "unplugin-vue-components": "^0.27.4",
    "unplugin-auto-import": "^0.18.3",
    "sass": "^1.80.6"                 // Element Plus 主题微调
  }
}
```

#### 6.2 cargo（`src-tauri/Cargo.toml` 新增）

```toml
[dependencies]
tauri = { version = "2", features = [] }                 # 已有
tauri-plugin-opener = "2"                                # 已有
serde = { version = "1", features = ["derive"] }         # 已有
serde_json = "1"                                         # 已有
tokio = { version = "1", features = ["full"] }
reqwest = { version = "0.12", features = ["rustls-tls", "stream", "json"] }
futures-util = "0.3"
rfd = "0.15"                  # 原生目录/文件选择
uuid = { version = "1", features = ["v4", "serde"] }
chrono = { version = "0.4", features = ["serde"] }
anyhow = "1"
thiserror = "1"
parking_lot = "0.12"          # 轻量锁，管理内存态历史/设置
```

### 7. 任务列表（按实现顺序，≤5 个）

> 硬约束：T01 为项目基础设施；每任务 ≥3 文件；尽量仅依赖 T01。

| Task ID | 任务名 | 源文件 | 依赖 | 优先级 |
|---|---|---|---|---|
| **T01** | **项目基础设施**：依赖声明、构建配置、样式与状态骨架、Tauri 窗口与权限 | `package.json`、`src-tauri/Cargo.toml`、`src-tauri/tauri.conf.json`、`src-tauri/capabilities/default.json`、`vite.config.ts`、`tsconfig.json`、`index.html`、`tailwind.config.js`、`postcss.config.js`、`src/style.css`、`src/main.ts`、`src/App.vue`（壳） | — | P0 |
| **T02** | **数据层**：前后端共享类型、常量、校验、服务封装、Pinia stores、Rust 模型与错误 | `src/types/models.ts`、`src/types/events.ts`、`src/constants/models.ts`、`src/constants/prompts.ts`、`src/constants/storage.ts`、`src/utils/format.ts`、`src/utils/size.ts`、`src/utils/id.ts`、`src/services/validation.ts`、`src/services/tauri.ts`、`src/services/events.ts`、`src/stores/settings.ts`、`src/stores/records.ts`、`src/stores/ui.ts`、`src-tauri/src/models.rs`、`src-tauri/src/error.rs` | T01 | P0 |
| **T03** | **Tauri 后端核心**：设置持久化、历史持久化、方舟 API 非流式+流式、下载器、全部命令与事件 | `src-tauri/src/settings.rs`、`src-tauri/src/history.rs`、`src-tauri/src/downloader.rs`、`src-tauri/src/ark_api.rs`、`src-tauri/src/events.rs`、`src-tauri/src/commands.rs`、`src-tauri/src/lib.rs`（重写） | T02 | P0 |
| **T04** | **主界面组件**：顶栏、对话列表、记录卡片、结果图栅格、底部输入区、参数胶囊与抽屉 | `src/components/layout/TopBar.vue`、`src/components/layout/StatusBar.vue`、`src/components/chat/RecordList.vue`、`src/components/chat/RecordCard.vue`、`src/components/chat/ResultImageGrid.vue`、`src/components/chat/EmptyStateExamples.vue`、`src/components/chat/RefImageThumbs.vue`、`src/components/composer/PromptComposer.vue`、`src/components/composer/ParamCapsules.vue`、`src/components/composer/RefImageUploader.vue`、`src/components/composer/SendButton.vue`、`src/components/params/ParamsDrawer.vue`、`src/components/params/AspectRatioGrid.vue`、`src/components/params/SizeInputs.vue` | T02 | P0 |
| **T05** | **设置页 + 灯箱 + 集成联调**：设置视图、全屏预览、App.vue 集成、端到端流程验证 | `src/components/settings/SettingsView.vue`、`src/components/lightbox/ImageLightbox.vue`、`src/App.vue`（终态集成）、`src/main.ts`（终态）、`docs/sequence-diagram.mermaid`、`docs/class-diagram.mermaid` | T03、T04 | P0 |

### 8. 共享知识（跨文件约定）

```
# 事件命名
- 格式：domain://action，统一在 src/constants/storage.ts 与 src-tauri/src/events.rs 各定义一份常量
- 前端订阅必须配对取消订阅（组件 onUnmounted 时）

# 存储键与文件
- 设置文件：{app_data_dir}/settings.json        （Rust 内部结构含 apiKey，不回传前端）
- 历史文件：{app_data_dir}/records.json         （数组根，整体读、防抖写）
- 图片落盘：{saveDir}/YYYYMMDD/{HHmmss}_{seq}.{ext}，seq 为当次生成内序号（从 1 开始）
- 参考图：仅存绝对路径，不复制文件；文件缺失时 UI 显示占位并允许移除

# API 与错误
- 方舟 Endpoint：https://ark.cn-beijing.volces.com/api/v3/images/generations
- 请求头：Authorization: Bearer {apiKey}；Content-Type: application/json
- 错误码约定（AppError.code）：
  AUTH_FAILED / MODERATION_BLOCKED / INVALID_PARAM / RATE_LIMITED /
  UPSTREAM_5XX / NETWORK / IO / CANCELLED / UNKNOWN
- 所有命令错误序列化为 { code, message }，前端在对应 Record 上展示，不弹全局错误框

# 生成参数约束
- storybook / comic 模式 = sequential_mode=auto + 前端拼接提示词前缀（见 src/constants/prompts.ts），提交给 Rust 时 sequentialMode 归一为 'auto'
- size 档位与 explicitSize 互斥：提交前由前端 buildRequest 二选一；Rust 侧兜底拒绝二者同填
- 参考图数 + max_images ≤ 15（仅 lite 组图时校验）

# 状态约定
- Record.status: generating / done / partial_failed / failed / cancelled
- Image.status: pending / downloading / ok / failed
- 收藏仅存于 ResultImage.favorite，随 records.json 持久化

# UI 文案
- 全部简体中文；时间显示 MM-DD HH:mm；耗时显示「xx.x s」
```

### 9. 任务依赖图

```mermaid
graph TD
    T01["T01 项目基础设施"] --> T02["T02 数据层"]
    T02 --> T03["T03 Tauri 后端核心"]
    T02 --> T04["T04 主界面组件"]
    T03 --> T05["T05 设置页+灯箱+集成联调"]
    T04 --> T05
```

---

## 附：主理人裁决落地映射

| 裁决 | 落地位置 |
|---|---|
| 故事书/连环画 = auto + 提示词前缀 | `src/constants/prompts.ts`（前缀模板）+ `services/tauri.ts::buildRequest` 拼接 |
| 预计花费展示省略 | 不出现任何计费 UI；`ParamsDrawer` 与 `ParamCapsules` 均不含花费字段 |
| 删除记录不删本地图片 | `commands.rs::delete_record` 仅移除 JSON 记录；UI 二次确认文案明确「不删除已保存的图片文件」 |
| lite 流式默认开启，设置页可改 | `AppSettings.defaultStream = true`；`ParamsDrawer` 开关绑定该默认值 |
| pro 生成中 spinner + 已等待秒数 | `RecordCard` 在 `status=generating` 时显示 `el-loading` + 每秒刷新计时器 |
