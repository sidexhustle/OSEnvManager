//! Operating-system integration for OS Environment Manager: the Windows registry and APIs, and WSL through
//! `wsl.exe`. Platform-independent pieces (traits, parsing of WSL output) compile everywhere so that the
//! application and its tests build on Linux CI as well.

pub mod apply;
pub mod storage;
pub mod store;
pub mod util;
#[cfg(windows)]
pub mod win;
pub mod wsl;

pub use util::{SysError, SysResult};
