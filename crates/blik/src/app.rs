//! The window's work, one file a topic. [`App`](crate::App), the state they all share, is in main.rs: a private field is seen in
//! its own file and the files below it.

mod answers;
pub(crate) mod args;
pub(crate) mod books;
pub(crate) mod commands;
pub(crate) mod culling;
pub(crate) mod edits;
pub(crate) mod exports;
pub(crate) mod flags;
pub(crate) mod folder;
pub(crate) mod frame;
pub(crate) mod help;
pub(crate) mod launch;
pub(crate) mod order;
mod picture_over;
mod picture_paint;
pub(crate) mod picture_view;
pub(crate) mod previews;
pub(crate) mod quit;
pub(crate) mod selftests;
mod settings_live;
pub(crate) mod shown;
pub(crate) mod start;
pub(crate) mod strip_view;
pub(crate) mod video_view;
