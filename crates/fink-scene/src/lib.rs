//! fink-scene —— 枫墨场景层
//! 白板页管理、PPT 联动、墨迹存盘回放、教学工具骨架。

pub mod storage;
pub mod ppt;

pub use storage::{InkDocument, Page};
pub use ppt::{LinkState, NullController, PptBackend, PptController, PptLink, SlideInfo};
