//! 桌面可执行入口：调用应用库中的桌面启动流程。

fn main() {
    if let Err(err) = downloader_app::run_desktop() {
        eprintln!("[Downloader] 启动失败: {err}");
        std::process::exit(1);
    }
}
