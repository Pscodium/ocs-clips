//! Gravação e corte de clipes. Não depende de Tauri: o app e o `clips-sim` usam o mesmo código.

pub mod h264;
pub mod library;
pub mod mp4;
pub mod profile;
pub mod reader;
pub mod recorder;
pub mod ring;
pub mod save;
pub mod timeline;
pub mod trim;

pub use capture_sys as capture;
