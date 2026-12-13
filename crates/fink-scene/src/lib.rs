//! fink-scene —— 枫墨场景层
//! 白板页管理、PPT 联动、墨迹存盘回放、教学工具骨架。

pub mod storage;
pub mod ppt;
pub mod canvas_state;
pub mod teaching;
pub mod plugin;
pub mod exhibit;
pub mod settings;
pub mod timecapsule;

pub use storage::{InkDocument, Page};
pub use ppt::{LinkState, NullController, PptBackend, PptController, PptLink, SlideInfo};
pub use canvas_state::{CanvasDoc, ViewTransform, grid_range};
pub use teaching::{CountdownTimer, NamePicker, Rng, fade_alpha};
pub use plugin::{Capability, HostEvent, LinkAction, Plugin, PluginHost, PluginManifest};
pub use exhibit::{ExhibitController, ExhibitSource, ExhibitState, ExhibitView};
pub use settings::{AppSettings, AutomationSettings, CanvasSettings, PenSettings};
pub use timecapsule::{encode_gif, IndexedFrame};
