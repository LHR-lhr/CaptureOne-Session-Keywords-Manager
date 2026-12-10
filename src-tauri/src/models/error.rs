use serde::{Deserialize, Serialize};

/// 与前端约定的错误类型（不包含具体错误信息，仅类型标识）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    // 系统级错误 (1xx)
    Unknown = 100,
    InvalidParams = 101,
    NotFound = 102,
    AlreadyExists = 103,

    // 文件操作错误 (2xx)
    PathNotAccessible = 200,
    FileReadFailed = 201,
    FileWriteFailed = 202,
    FileCorrupted = 203,

    // 扫描错误 (3xx)
    ScanInProgress = 300,
    ScanFailed = 301,
    NoValidPath = 302,
    ScanCancelled = 303,

    // 解析错误 (4xx)
    ParseFailed = 400,
    InvalidFormat = 401,

    // 存储错误 (5xx)
    StorageReadFailed = 500,
    StorageWriteFailed = 501,
    DataCorrupted = 502,
}

/// 错误响应结构
#[derive(Debug, Serialize, Deserialize)]
pub struct AppError {
    pub code: ErrorCode,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context: Option<String>, // 可选的上下文标识（如文件名），非错误描述
}

impl AppError {
    pub fn new(code: ErrorCode) -> Self {
        Self {
            code,
            context: None,
        }
    }
}

impl From<std::io::Error> for AppError {
    fn from(e: std::io::Error) -> Self {
        match e.kind() {
            std::io::ErrorKind::NotFound => AppError::new(ErrorCode::NotFound),
            std::io::ErrorKind::PermissionDenied => AppError::new(ErrorCode::PathNotAccessible),
            _ => AppError::new(ErrorCode::FileReadFailed),
        }
    }
}
