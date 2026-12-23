pub mod console;
pub mod scene;
pub mod text;

#[cfg(windows)]
mod dwrite;
#[cfg(windows)]
mod render;
#[cfg(windows)]
mod window;

pub use console::{Console, ConsoleEvent, ConsoleKey, ConsoleKind, ConsoleLine};
pub use scene::{Item, Scene, TextRun};
pub use text::{Face, EMBEDDED_FONTS, face};

#[cfg(windows)]
pub use dwrite::TextMetrics;
#[cfg(windows)]
pub use render::{PresentError, Presenter};
#[cfg(windows)]
pub use window::{RawHwnd, client_size, find_game_window, game_client_area};
