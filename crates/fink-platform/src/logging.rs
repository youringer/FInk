//! 崩溃处理与日志分级
//!
//! 结构化日志落 E 盘（不占 C 盘），panic 时写崩溃现场并落盘。
//! 纯逻辑部分（格式化、级别过滤、轮转）可单测。

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// 日志级别
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Trace = 0,
    Debug = 1,
    Info = 2,
    Warn = 3,
    Error = 4,
}

impl Level {
    pub fn as_str(self) -> &'static str {
        match self {
            Level::Trace => "TRACE", Level::Debug => "DEBUG", Level::Info => "INFO",
            Level::Warn => "WARN", Level::Error => "ERROR",
        }
    }
}

/// 单条日志
#[derive(Clone, Debug, PartialEq)]
pub struct LogEntry {
    pub level: Level,
    pub target: String,
    pub message: String,
    pub time_ms: u64,
}

impl LogEntry {
    /// 格式化为一行文本
    pub fn format_line(&self) -> String {
        let mut s = String::new();
        let _ = write!(s, "[{}] {:5} {} :: {}",
            self.time_ms, self.level.as_str(), self.target, self.message);
        s
    }
}

/// 级别过滤器：只记录 >= min 的级别
#[derive(Clone, Copy, Debug)]
pub struct LevelFilter {
    pub min: Level,
}

impl Default for LevelFilter {
    fn default() -> Self {
        Self { min: Level::Info }
    }
}

impl LevelFilter {
    pub fn accepts(&self, level: Level) -> bool {
        level >= self.min
    }
}

/// 日志缓冲（线程安全，落盘前先在内存）
#[derive(Debug, Default)]
pub struct LogBuffer {
    entries: Mutex<Vec<LogEntry>>,
    filter: Mutex<LevelFilter>,
}

impl LogBuffer {
    pub fn new(min: Level) -> Self {
        Self {
            entries: Mutex::new(Vec::new()),
            filter: Mutex::new(LevelFilter { min }),
        }
    }

    pub fn push(&self, entry: LogEntry) -> bool {
        let accepted = self.filter.lock().unwrap().accepts(entry.level);
        if accepted {
            self.entries.lock().unwrap().push(entry);
        }
        accepted
    }

    pub fn len(&self) -> usize {
        self.entries.lock().unwrap().len()
    }

    pub fn is_empty(&self) -> bool { self.len() == 0 }

    pub fn set_filter(&self, min: Level) {
        *self.filter.lock().unwrap() = LevelFilter { min };
    }

    /// 写出到文件（追加），返回写入行数
    pub fn flush_to(&self, path: &Path) -> std::io::Result<usize> {
        let entries = self.entries.lock().unwrap();
        let mut text = String::new();
        for e in entries.iter() {
            text.push_str(&e.format_line());
            text.push('\n');
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        use std::io::Write;
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(path)?;
        f.write_all(text.as_bytes())?;
        Ok(entries.len())
    }
}

/// 日志目录（E 盘，保护 C 盘）
pub fn log_dir() -> PathBuf {
    Path::new("E:/FInk/logs").to_path_buf()
}

pub fn current_log_path() -> PathBuf {
    log_dir().join("fink.log")
}

pub fn crash_log_path() -> PathBuf {
    log_dir().join("crash.log")
}

/// 安装 panic hook：崩溃时写 crash.log
pub fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let msg = info.payload().downcast_ref::<&str>()
            .copied()
            .or_else(|| info.payload().downcast_ref::<String>().map(|s| s.as_str()))
            .unwrap_or("(unknown panic)");
        let location = info.location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "(no location)".into());
        let line = LogEntry {
            level: Level::Error,
            target: "panic".into(),
            message: format!("{} @ {}", msg, location),
            time_ms: crate::now_ms_u64(),
        }.format_line();
        let _ = std::fs::create_dir_all(log_dir());
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true).append(true).open(crash_log_path())
        {
            let _ = writeln!(f, "{}", line);
        }
        eprintln!("{}", line);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn level_ordering() {
        assert!(Level::Trace < Level::Info);
        assert!(Level::Error > Level::Warn);
    }

    #[test]
    fn filter_rejects_below_min() {
        let f = LevelFilter { min: Level::Warn };
        assert!(!f.accepts(Level::Info));
        assert!(f.accepts(Level::Warn));
        assert!(f.accepts(Level::Error));
    }

    #[test]
    fn entry_format_contains_fields() {
        let e = LogEntry {
            level: Level::Warn, target: "test".into(), message: "hello".into(), time_ms: 123,
        };
        let line = e.format_line();
        assert!(line.contains("WARN") && line.contains("test") && line.contains("hello"));
    }

    #[test]
    fn buffer_respects_filter() {
        let b = LogBuffer::new(Level::Warn);
        assert!(!b.push(LogEntry { level: Level::Info, target: "t".into(), message: "m".into(), time_ms: 0 }));
        assert!(b.push(LogEntry { level: Level::Error, target: "t".into(), message: "m".into(), time_ms: 0 }));
        assert_eq!(b.len(), 1);
    }

    #[test]
    fn flush_creates_file() {
        let dir = Path::new("E:/FInk/tmp/log_test");
        let path = dir.join("t.log");
        let _ = std::fs::remove_dir_all(dir);
        let b = LogBuffer::new(Level::Trace);
        b.push(LogEntry { level: Level::Info, target: "t".into(), message: "hello".into(), time_ms: 1 });
        assert_eq!(b.flush_to(&path).unwrap(), 1);
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("hello"));
        let _ = std::fs::remove_dir_all(dir);
    }
}
