/// Localization info
pub mod localization;
pub use localization::*;

/// ysc output files
pub mod compiled;
pub use compiled::*;

/// All features which require std go here.
/// This is primarily useful for std::fs support.
// TODO: This could be made no-std fairly easily -- just replace Path types with
// strings and omit filesystem interactions.
#[cfg(feature = "std")]
mod std;
#[cfg(feature = "std")]
pub use std::*;

/// The supported version of the `ysc`. See <https://github.com/YarnSpinnerTool/YarnSpinner-Console>
pub const SUPPORTED_YSC_VERSION: &str = "2.5.0";
