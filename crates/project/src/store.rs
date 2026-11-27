//! 项目工程文件原子存储与跨进程排他锁管理。
//!
//! 严格校验 `schema_version = 2` 与全量领域引用不变量，通过同目录 `.lock` 文件锁、
//! 临时文件写入、`sync_all()` 与原子 `rename` 保障多进程协同写入安全，并返回 SHA-256 指纹。

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use astahrust_model::{ProjectDocument, SCHEMA_VERSION};
use sha2::{Digest, Sha256};

static TMP_COUNTER: AtomicU64 = AtomicU64::new(1);

/// 项目工程存储、解析、事务与规则校验统一错误类型。
#[derive(Debug, thiserror::Error)]
pub enum ProjectError {
    #[error("IO 错误: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON 序列化/反序列化错误: {0}")]
    Json(#[from] serde_json::Error),
    #[error("不支持的项目 Schema 版本 {0}（当前仅支持 schema_version = 2）")]
    InvalidSchema(u32),
    #[error("领域引用不变量校验失败: {}", .0.join("; "))]
    InvariantViolation(Vec<String>),
    #[error("DOCX 文档解析失败: {0}")]
    DocxError(String),
    #[error("未找到目标资源: {0}")]
    NotFound(String),
    #[error("批处理事务执行失败: {0}")]
    BatchError(String),
}

/// 跨进程排他文件锁守卫（Drop 时自动释放底层系统文件锁）。
pub(crate) struct ProjectLockGuard {
    _file: File,
}

/// 为指定项目路径获取同目录 `<filename>.lock` 的跨进程排他锁。
pub(crate) fn acquire_project_lock(path: &Path) -> Result<ProjectLockGuard, ProjectError> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let lock_path = lock_file_path(path);
    let file = OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .truncate(false)
        .open(lock_path)?;
    file.lock()?;
    Ok(ProjectLockGuard { _file: file })
}

fn lock_file_path(path: &Path) -> PathBuf {
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("project.json");
    let lock_name = format!("{file_name}.lock");
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.join(lock_name),
        _ => PathBuf::from(lock_name),
    }
}

/// 创建一个新的 V2 空项目文档并原子落盘。
pub fn create_project(
    path: &Path,
    name: &str,
    description: &str,
) -> Result<ProjectDocument, ProjectError> {
    let mut doc = ProjectDocument::new("", name, description);
    doc.id = doc.allocate_id("proj");
    save_project_atomic(path, &doc)?;
    Ok(doc)
}

/// 加载并校验项目文件（强制校验 `schema_version == 2` 与全量不变量）。
pub fn load_project(path: &Path) -> Result<ProjectDocument, ProjectError> {
    let _lock = acquire_project_lock(path)?;
    load_project_unlocked(path)
}

/// 在已持锁状态下加载并校验项目文件。
pub(crate) fn load_project_unlocked(path: &Path) -> Result<ProjectDocument, ProjectError> {
    let text = fs::read_to_string(path)?;
    let raw: serde_json::Value = serde_json::from_str(&text)?;
    if let Some(ver) = raw.get("schema_version").and_then(|v| v.as_u64()) {
        if ver != u64::from(SCHEMA_VERSION) {
            return Err(ProjectError::InvalidSchema(ver as u32));
        }
    } else {
        return Err(ProjectError::InvalidSchema(0));
    }

    let doc: ProjectDocument = serde_json::from_value(raw)?;
    if doc.schema_version != SCHEMA_VERSION {
        return Err(ProjectError::InvalidSchema(doc.schema_version));
    }
    doc.validate_invariants()
        .map_err(ProjectError::InvariantViolation)?;
    Ok(doc)
}

/// 原子保存项目文档到磁盘并返回写入内容的 SHA-256 十六进制指纹。
///
/// 流程：获取跨进程排他锁 -> 校验领域不变量 -> 写入同目录临时文件 -> `sync_all()` -> 原子 `rename`。
pub fn save_project_atomic(path: &Path, doc: &ProjectDocument) -> Result<String, ProjectError> {
    let _lock = acquire_project_lock(path)?;
    save_project_atomic_unlocked(path, doc)
}

/// 在已持锁状态下执行不变量校验与原子写盘。
pub(crate) fn save_project_atomic_unlocked(
    path: &Path,
    doc: &ProjectDocument,
) -> Result<String, ProjectError> {
    if doc.schema_version != SCHEMA_VERSION {
        return Err(ProjectError::InvalidSchema(doc.schema_version));
    }
    doc.validate_invariants()
        .map_err(ProjectError::InvariantViolation)?;

    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }

    let bytes = serde_json::to_vec_pretty(doc)?;
    let sha256 = compute_sha256_hex(&bytes);

    let seq = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("project.json");
    let tmp_name = format!(".{file_name}.tmp.{}.{seq}", std::process::id());
    let tmp_path = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.join(tmp_name),
        _ => PathBuf::from(tmp_name),
    };

    {
        let mut tmp_file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&tmp_path)?;
        tmp_file.write_all(&bytes)?;
        tmp_file.sync_all()?;
    }

    if let Err(err) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(ProjectError::Io(err));
    }

    Ok(sha256)
}

/// 计算字节切片的小写 SHA-256 十六进制摘要。
pub(crate) fn compute_sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(digest.len() * 2);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(out, "{b:02x}");
    }
    out
}

/// 生成当前 UTC 时间的简易 ISO-8601 字符串（仅依赖标准库）。
pub(crate) fn current_utc_timestamp() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format_unix_secs_iso(secs)
}

fn format_unix_secs_iso(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let hour = rem / 3_600;
    let minute = (rem % 3_600) / 60;
    let second = rem % 60;

    // Howard Hinnant civil-from-days 算法
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };

    format!("{year:04}-{m:02}-{d:02}T{hour:02}:{minute:02}:{second:02}Z")
}
