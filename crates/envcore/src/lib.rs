//! Platform-independent domain logic for OS Environment Manager.
//!
//! Nothing in this crate talks to the registry, starts processes or touches WSL; operating-system access goes
//! through the `envsys` crate. Functions that need file-system information take a probe or an explicit path.

pub mod backup;
pub mod changes;
pub mod classify;
pub mod crypto;
pub mod envmap;
pub mod expand;
pub mod model;
pub mod names;
pub mod pathlist;
pub mod rows;
pub mod sensitive;
pub mod shellcfg;
pub mod timefmt;
pub mod winenv;

pub use envmap::{EnvMap, Flavor};
