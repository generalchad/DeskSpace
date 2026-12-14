#![forbid(unsafe_code)]

pub mod error;
pub mod icons;
mod migrate_legacy;
pub mod pack;
pub mod schema;
pub mod settings_backup;
pub mod store;
pub mod theme_file;

pub use error::ConfigError;
pub use icons::{ICON_SETS, IconSetSpec, IconStore, default_set, icon_set};
pub use pack::{PackHeader, PackKind};
pub use schema::{
    CURRENT_VERSION, Config, IconDownloads, NEW_SPACE_SIZE_RANGE, NewLens, NewSpaceIcon,
    PrivacyChoices, WindowSettings,
};
pub use settings_backup::SettingsBackup;
pub use store::ConfigStore;
pub use theme_file::ThemeFile;
