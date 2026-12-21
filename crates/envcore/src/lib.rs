//! Platform-independent domain logic for OS Environment Manager.
//!
//! Nothing in this crate talks to the registry, starts processes or touches WSL; operating-system access goes
//! through the `envsys` crate. Functions that need file-system information take a probe or an explicit path.

pub mod backup;
pub mod changes;
pub mod classify;
pub mod compare;
pub mod crypto;
pub mod diagnostics;
pub mod envmap;
pub mod exchange;
pub mod expand;
pub mod lookup;
pub mod model;
pub mod names;
pub mod pathlist;
pub mod profiles;
pub mod rows;
pub mod sensitive;
pub mod shellcfg;
pub mod timefmt;
pub mod winenv;

pub use envmap::{EnvMap, Flavor};
