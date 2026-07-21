//! 历史记录持久化：{app_data_dir}/records.json
//! 整体读、防抖写；upsert 以 record.id 为键整体替换（幂等）。

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use parking_lot::{Mutex, RwLock};
use tauri::{AppHandle, Manager};

use crate::error::AppError;
use crate::models::{GenerationRecord, RecordFilterDto};

const RECORDS_FILE: &str = "records.json";
/// 防抖窗口：连续事件高峰期合并落盘
const DEBOUNCE_MS: u64 = 300;

pub struct HistoryRepo {
    records: RwLock<Vec<GenerationRecord>>,
    path: PathBuf,
    /// 防抖句柄：每次变更重置
    save_task: Mutex<Option<tokio::task::JoinHandle<()>>>,
}

impl HistoryRepo {
    /// 启动时加载；损坏文件备份后从空开始
    pub fn load(app: &AppHandle) -> Result<Self, AppError> {
        let dir = app
            .path()
            .app_data_dir()
            .map_err(|e| AppError::Io(format!("无法解析应用数据目录: {}", e)))?;
        std::fs::create_dir_all(&dir)?;
        let path = dir.join(RECORDS_FILE);
        let mut records: Vec<GenerationRecord> = if path.exists() {
            let raw = std::fs::read_to_string(&path)?;
            match serde_json::from_str::<Vec<GenerationRecord>>(&raw) {
                Ok(v) => v,
                Err(e) => {
                    log::warn!("records.json 解析失败，备份并重建: {}", e);
                    let backup = path.with_extension("json.bak");
                    let _ = std::fs::rename(&path, &backup);
                    Vec::new()
                }
            }
        } else {
            Vec::new()
        };
        // 旧数据迁移：session_id 为空时用记录自身 id（一条记录 = 一个会话）
        for r in records.iter_mut() {
            if r.session_id.is_empty() {
                r.session_id = r.id.clone();
            }
        }
        // 保证按创建时间倒序
        records.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        Ok(Self {
            records: RwLock::new(records),
            path,
            save_task: Mutex::new(None),
        })
    }

    pub fn get(&self, record_id: &str) -> Option<GenerationRecord> {
        self.records.read().iter().find(|r| r.id == record_id).cloned()
    }

    /// 会话聚合列表（侧边栏用，全量，按最新时间倒序）
    pub fn list_sessions(&self) -> Vec<crate::models::SessionSummary> {
        use crate::models::SessionSummary;
        use std::collections::HashMap;
        let records = self.records.read();
        let mut map: HashMap<String, SessionSummary> = HashMap::new();
        for r in records.iter() {
            let e = map
                .entry(r.session_id.clone())
                .or_insert_with(|| SessionSummary {
                    session_id: r.session_id.clone(),
                    title: r.title.clone(),
                    prompt: r.prompt.clone(),
                    latest_at: r.created_at,
                    count: 0,
                    has_generating: false,
                    last_status: r.status,
                });
            e.count += 1;
            if r.status == crate::models::RecordStatus::Generating {
                e.has_generating = true;
            }
            if r.created_at >= e.latest_at {
                e.latest_at = r.created_at;
                e.title = r.title.clone();
                e.prompt = r.prompt.clone();
                e.last_status = r.status;
            }
        }
        let mut list: Vec<_> = map.into_values().collect();
        list.sort_by(|a, b| b.latest_at.cmp(&a.latest_at));
        list
    }

    /// 分页 + 过滤查询（内存中过滤后切片）
    pub fn list(
        &self,
        offset: usize,
        limit: usize,
        filter: &RecordFilterDto,
    ) -> Vec<GenerationRecord> {
        let records = self.records.read();
        records
            .iter()
            .filter(|r| {
                if let Some(m) = &filter.model {
                    if &r.model != m {
                        return false;
                    }
                }
                if filter.only_favorites && !r.results.iter().any(|i| i.favorite) {
                    return false;
                }
                if let Some((start, end)) = &filter.date_range {
                    let key = date_key(r.created_at);
                    if key < *start || key > *end {
                        return false;
                    }
                }
                if let Some(sid) = &filter.session_id {
                    if !sid.is_empty() && &r.session_id != sid {
                        return false;
                    }
                }
                true
            })
            .skip(offset)
            .take(limit)
            .cloned()
            .collect()
    }

    /// 以 record.id 为键整体替换；不存在则插入并保持倒序
    pub fn upsert(&self, record: GenerationRecord) {
        {
            let mut records = self.records.write();
            if let Some(idx) = records.iter().position(|r| r.id == record.id) {
                records[idx] = record;
            } else {
                records.push(record);
            }
            records.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        }
        self.schedule_save();
    }

    /// 删除记录（不删除本地图片文件）
    pub fn delete(&self, record_id: &str) -> bool {
        let removed = {
            let mut records = self.records.write();
            let before = records.len();
            records.retain(|r| r.id != record_id);
            records.len() != before
        };
        if removed {
            self.schedule_save();
        }
        removed
    }

    /// 删除某会话的全部记录，返回删除条数
    pub fn delete_by_session(&self, session_id: &str) -> usize {
        let removed = {
            let mut records = self.records.write();
            let before = records.len();
            records.retain(|r| r.session_id != session_id);
            before - records.len()
        };
        if removed > 0 {
            self.schedule_save();
        }
        removed
    }

    /// 重命名某会话的全部记录标题，返回更新条数
    pub fn rename_by_session(&self, session_id: &str, title: &str) -> usize {
        let count = {
            let mut records = self.records.write();
            let mut n = 0;
            for r in records.iter_mut().filter(|r| r.session_id == session_id) {
                r.title = title.to_string();
                n += 1;
            }
            n
        };
        if count > 0 {
            self.schedule_save();
        }
        count
    }

    /// 重命名记录标题
    pub fn rename(&self, record_id: &str, title: &str) -> bool {
        let ok = {
            let mut records = self.records.write();
            if let Some(rec) = records.iter_mut().find(|r| r.id == record_id) {
                rec.title = title.to_string();
                true
            } else {
                false
            }
        };
        if ok {
            self.schedule_save();
        }
        ok
    }

    /// 单图收藏切换
    pub fn toggle_favorite(&self, record_id: &str, image_id: &str, favorite: bool) -> bool {
        let ok = {
            let mut records = self.records.write();
            if let Some(rec) = records.iter_mut().find(|r| r.id == record_id) {
                if let Some(img) = rec.results.iter_mut().find(|i| i.id == image_id) {
                    img.favorite = favorite;
                    true
                } else {
                    false
                }
            } else {
                false
            }
        };
        if ok {
            self.schedule_save();
        }
        ok
    }

    /// 防抖保存：取消上一个 pending 任务，300ms 后落盘
    fn schedule_save(&self) {
        let mut guard = self.save_task.lock();
        if let Some(handle) = guard.take() {
            handle.abort();
        }
        let path = self.path.clone();
        let snapshot = self.records.read().clone();
        *guard = Some(tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(DEBOUNCE_MS)).await;
            match serde_json::to_string_pretty(&snapshot) {
                Ok(json) => {
                    if let Err(e) = tokio::fs::write(&path, json).await {
                        log::error!("records.json 写入失败: {}", e);
                    }
                }
                Err(e) => log::error!("records.json 序列化失败: {}", e),
            }
        }));
    }

}

/// epoch ms → 本地日期 "YYYY-MM-DD"
fn date_key(epoch_ms: i64) -> String {
    chrono::DateTime::from_timestamp_millis(epoch_ms)
        .map(|dt| dt.with_timezone(&chrono::Local).format("%Y-%m-%d").to_string())
        .unwrap_or_default()
}

pub type SharedHistory = Arc<HistoryRepo>;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{
        GenerateParamsDto, GenerationRecord, ModelId, OutputFormat, RecordStatus, ResultImage,
        SequentialMode, SizeTier,
    };

    fn make_record(id: &str, created_at: i64) -> GenerationRecord {
        GenerationRecord {
            id: id.to_string(),
            created_at,
            model: ModelId::Lite,
            prompt: "p".to_string(),
            final_prompt: "p".to_string(),
            params: GenerateParamsDto {
                model: ModelId::Lite,
                prompt: "p".to_string(),
                ref_images: vec![],
                sequential_mode: SequentialMode::Off,
                size_tier: SizeTier::K2,
                explicit_size: None,
                aspect_ratio: "auto".to_string(),
                max_images: 1,
                stream: false,
                web_search: false,
                output_format: OutputFormat::Jpeg,
            },
            ref_images: vec![],
            results: vec![ResultImage::pending(format!("{}-img1", id))],
            elapsed_ms: None,
            api_elapsed_ms: None,
            download_elapsed_ms: None,
            status: RecordStatus::Done,
            error: None,
            title: "p".to_string(),
            session_id: id.to_string(),
        }
    }

    fn repo_without_disk() -> HistoryRepo {
        HistoryRepo {
            records: RwLock::new(Vec::new()),
            path: std::env::temp_dir().join("am_history_test_records.json"),
            save_task: Mutex::new(None),
        }
    }

    #[tokio::test]
    async fn upsert_inserts_and_keeps_desc_order() {
        let repo = repo_without_disk();
        repo.upsert(make_record("a", 1000));
        repo.upsert(make_record("b", 3000));
        repo.upsert(make_record("c", 2000));
        let ids: Vec<String> = repo.records.read().iter().map(|r| r.id.clone()).collect();
        assert_eq!(ids, vec!["b", "c", "a"]);
    }

    #[tokio::test]
    async fn upsert_replaces_existing_record_idempotently() {
        let repo = repo_without_disk();
        repo.upsert(make_record("a", 1000));
        let mut updated = make_record("a", 1000);
        updated.status = RecordStatus::Failed;
        repo.upsert(updated);
        let records = repo.records.read();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].status, RecordStatus::Failed);
    }

    #[tokio::test]
    async fn delete_removes_and_reports() {
        let repo = repo_without_disk();
        repo.upsert(make_record("a", 1000));
        assert!(repo.delete("a"));
        assert!(!repo.delete("a")); // 已删除，再次删除返回 false
        assert!(repo.records.read().is_empty());
    }

    #[tokio::test]
    async fn toggle_favorite_sets_flag() {
        let repo = repo_without_disk();
        repo.upsert(make_record("a", 1000));
        assert!(repo.toggle_favorite("a", "a-img1", true));
        let rec = repo.get("a").unwrap();
        assert!(rec.results[0].favorite);
        // 不存在的记录/图片
        assert!(!repo.toggle_favorite("nope", "a-img1", true));
        assert!(!repo.toggle_favorite("a", "nope", true));
    }

    #[tokio::test]
    async fn list_filters_by_model_and_favorites() {
        let repo = repo_without_disk();
        repo.upsert(make_record("a", 1000));
        let mut b = make_record("b", 2000);
        b.model = ModelId::Pro;
        repo.upsert(b);
        repo.toggle_favorite("a", "a-img1", true);

        let all = repo.list(0, 10, &RecordFilterDto::default());
        assert_eq!(all.len(), 2);

        let fav_only = repo.list(
            0,
            10,
            &RecordFilterDto {
                only_favorites: true,
                model: None,
                date_range: None,
                session_id: None,
            },
        );
        assert_eq!(fav_only.len(), 1);
        assert_eq!(fav_only[0].id, "a");

        let pro_only = repo.list(
            0,
            10,
            &RecordFilterDto {
                only_favorites: false,
                model: Some(ModelId::Pro),
                date_range: None,
                session_id: None,
            },
        );
        assert_eq!(pro_only.len(), 1);
        assert_eq!(pro_only[0].id, "b");
    }

    #[tokio::test]
    async fn list_pagination_slices() {
        let repo = repo_without_disk();
        for i in 0..5 {
            repo.upsert(make_record(&format!("r{}", i), 1000 * (i as i64 + 1)));
        }
        let page = repo.list(1, 2, &RecordFilterDto::default());
        assert_eq!(page.len(), 2);
        // created_at: r0=1000 … r4=5000；倒序 r4,r3,r2,r1,r0 → skip(1) → r3,r2
        assert_eq!(page[0].id, "r3");
        assert_eq!(page[1].id, "r2");
    }

    #[tokio::test]
    async fn date_filter_matches_local_date() {
        let repo = repo_without_disk();
        // 2025-03-05 12:00:00 UTC 附近的 epoch ms
        let ts = chrono::DateTime::from_timestamp_millis(1741176000000).unwrap();
        repo.upsert(make_record("a", ts.timestamp_millis()));
        let key = date_key(ts.timestamp_millis());
        assert_eq!(key.len(), 10);
        let filtered = repo.list(
            0,
            10,
            &RecordFilterDto {
                only_favorites: false,
                model: None,
                date_range: Some((key.clone(), key.clone())),
                session_id: None,
            },
        );
        assert_eq!(filtered.len(), 1);
        let miss = repo.list(
            0,
            10,
            &RecordFilterDto {
                only_favorites: false,
                model: None,
                date_range: Some(("1999-01-01".to_string(), "1999-01-02".to_string())),
                session_id: None,
            },
        );
        assert!(miss.is_empty());
    }

    #[tokio::test]
    async fn debounce_constant_is_300ms() {
        assert_eq!(DEBOUNCE_MS, 300);
    }
}
