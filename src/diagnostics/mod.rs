// Kullanıcının kendi isteğiyle oluşturduğu hata raporu dosyası; hiçbir şey kendiliğinden gönderilmez
// The bug report file the user creates on request; nothing is ever sent by the app
pub mod event_log;
mod report;
mod scrub;
mod system;

#[cfg(test)]
mod report_tests;

pub use report::{create_report, report_file_name};
pub use system::{default_report_dir, reveal_in_explorer};
