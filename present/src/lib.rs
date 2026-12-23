pub mod console;
pub mod line;
pub mod logtree;
pub mod scene;
pub mod text;

#[cfg(windows)]
pub mod clipboard;

#[cfg(windows)]
mod dwrite;
#[cfg(windows)]
mod render;
#[cfg(windows)]
mod window;

pub use console::{
    COMMANDS, CommandSpec, Console, ConsoleCommand, ConsoleEvent, ConsoleKey, ConsoleKind,
    ConsoleLine, Filter, FilterLevel, Fold, Mods, filter_of, level_of, matches, on_off, rest,
    said_level, shared, without_colours, words,
};
pub use line::{LineEdit, clean_paste};
pub use logtree::{Node, cut_to, preview, read_tree, sized};
pub use scene::{Item, Scene, TextRun};
pub use text::{Face, EMBEDDED_FONTS, face};

#[cfg(windows)]
pub use clipboard::{clipboard_text, set_clipboard_text};
#[cfg(windows)]
pub use dwrite::TextMetrics;
#[cfg(windows)]
pub use render::{PresentError, Presenter};
#[cfg(windows)]
pub use window::{RawHwnd, client_size, find_game_window, game_client_area};
