//! 开机自启动：按平台维护系统自启项。
//!
//! - Linux / BSD：XDG Autostart，写入 `~/.config/autostart/downloader.desktop`
//! - macOS：LaunchAgent，写入 `~/Library/LaunchAgents/com.downloader.app.plist`
//! - Windows：注册表 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`
//!
//! 调用方只需关心「开启 / 关闭」，具体路径与格式由本模块封装。

use std::path::PathBuf;

#[cfg(not(target_os = "android"))]
use std::path::Path;

use crate::infrastructure::error::CoreError;

/// 自启项显示名称（Windows 注册表值名 / 应用名）
pub const APP_NAME: &str = "Downloader";

/// 是否已开启开机自启动（读取系统真实状态）
pub fn is_enabled() -> bool {
    #[cfg(target_os = "windows")]
    {
        windows::is_enabled()
    }
    #[cfg(target_os = "macos")]
    {
        macos::is_enabled()
    }
    #[cfg(all(unix, not(target_os = "macos"), not(target_os = "android")))]
    {
        linux::is_enabled()
    }
    #[cfg(target_os = "android")]
    {
        false
    }
}

/// 开启或关闭开机自启动，指向当前可执行文件
pub fn set_enabled(enabled: bool) -> Result<(), CoreError> {
    if enabled {
        let exe = current_exe()?;
        #[cfg(target_os = "windows")]
        {
            windows::enable(&exe)
        }
        #[cfg(target_os = "macos")]
        {
            macos::enable(&exe)
        }
        #[cfg(all(unix, not(target_os = "macos"), not(target_os = "android")))]
        {
            linux::enable(&exe)
        }
        #[cfg(target_os = "android")]
        {
            let _ = exe;
            Err(CoreError::Internal("Android 不支持开机自启动".to_string()))
        }
    } else {
        #[cfg(target_os = "windows")]
        {
            windows::disable()
        }
        #[cfg(target_os = "macos")]
        {
            macos::disable()
        }
        #[cfg(all(unix, not(target_os = "macos"), not(target_os = "android")))]
        {
            linux::disable()
        }
        #[cfg(target_os = "android")]
        {
            Ok(())
        }
    }
}

/// 启动时同步：开启状态下刷新自启项，确保可执行文件路径与当前一致
pub fn sync(enabled: bool) -> Result<(), CoreError> {
    #[cfg(target_os = "android")]
    {
        let _ = enabled;
        Ok(())
    }
    #[cfg(not(target_os = "android"))]
    {
        if enabled {
            set_enabled(true)
        } else {
            Ok(())
        }
    }
}

/// 获取当前可执行文件的绝对路径（解析软链接，避免自启项指向临时路径）
fn current_exe() -> Result<PathBuf, CoreError> {
    let exe = std::env::current_exe().map_err(|e| CoreError::Io(e.to_string()))?;
    Ok(exe.canonicalize().unwrap_or(exe))
}

/// 按 Desktop Entry 规范为 Exec 字段加引号：
/// 含空格等字符时整体加双引号，并对 `"` `` ` `` `$` `\` 转义。
#[cfg(all(unix, not(target_os = "macos"), not(target_os = "android")))]
fn quote_exec_arg(arg: &str) -> String {
    let needs_quote = arg.is_empty()
        || arg.chars().any(|c| {
            c.is_whitespace()
                || matches!(
                    c,
                    '"' | '\''
                        | '\\'
                        | '$'
                        | '`'
                        | ';'
                        | '#'
                        | '&'
                        | '|'
                        | '<'
                        | '>'
                        | '('
                        | ')'
                        | '*'
                )
        });
    if !needs_quote {
        return arg.to_string();
    }
    let mut out = String::with_capacity(arg.len() + 2);
    out.push('"');
    for c in arg.chars() {
        if matches!(c, '"' | '`' | '$' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
    out
}

#[cfg(all(unix, not(target_os = "macos"), not(target_os = "android")))]
mod linux {
    use super::*;

    const FILE_NAME: &str = "downloader.desktop";

    /// 自启文件路径：遵循 XDG_CONFIG_HOME，缺省为 ~/.config
    pub(super) fn entry_path() -> Option<PathBuf> {
        let base = dirs::config_dir()?;
        Some(base.join("autostart").join(FILE_NAME))
    }

    /// 生成 Desktop Entry 文件内容
    pub(super) fn desktop_entry(exe: &Path) -> String {
        let exec = quote_exec_arg(&exe.to_string_lossy());
        format!(
            "[Desktop Entry]\n\
             Type=Application\n\
             Version=1.0\n\
             Name={name}\n\
             Comment=多线程下载管理器\n\
             Exec={exec}\n\
             Terminal=false\n\
             StartupNotify=false\n\
             Categories=Network;FileTransfer;\n\
             X-GNOME-Autostart-enabled=true\n\
             X-GNOME-Autostart-Delay=3\n",
            name = APP_NAME,
            exec = exec,
        )
    }

    pub(super) fn is_enabled() -> bool {
        entry_path().map(|p| p.is_file()).unwrap_or(false)
    }

    pub(super) fn enable(exe: &Path) -> Result<(), CoreError> {
        let path =
            entry_path().ok_or_else(|| CoreError::Internal("无法定位用户配置目录".to_string()))?;
        write_entry(&path, exe)
    }

    pub(super) fn disable() -> Result<(), CoreError> {
        match entry_path() {
            Some(path) => remove_entry(&path),
            None => Ok(()),
        }
    }

    fn write_entry(path: &Path, exe: &Path) -> Result<(), CoreError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, desktop_entry(exe))?;
        Ok(())
    }

    fn remove_entry(path: &Path) -> Result<(), CoreError> {
        match std::fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(CoreError::Io(e.to_string())),
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn desktop_entry_quotes_paths_with_spaces() {
            let entry = desktop_entry(Path::new("/opt/my apps/downloader"));
            assert!(entry.contains("Exec=\"/opt/my apps/downloader\"\n"));
            assert!(entry.contains("Type=Application\n"));
            assert!(entry.contains("X-GNOME-Autostart-enabled=true\n"));
        }

        #[test]
        fn desktop_entry_keeps_plain_paths_unquoted() {
            let entry = desktop_entry(Path::new("/usr/local/bin/downloader-app"));
            assert!(entry.contains("Exec=/usr/local/bin/downloader-app\n"));
        }

        #[test]
        fn quote_exec_escapes_special_chars() {
            assert_eq!(quote_exec_arg("/tmp/a\"b$c"), "\"/tmp/a\\\"b\\$c\"");
            assert_eq!(quote_exec_arg("plain"), "plain");
        }

        #[test]
        fn write_and_remove_entry_roundtrip() {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("autostart").join("downloader.desktop");
            let exe = Path::new("/opt/downloader/downloader-app");
            write_entry(&path, exe).unwrap();
            assert!(path.is_file());
            let content = std::fs::read_to_string(&path).unwrap();
            assert!(content.contains("Exec=/opt/downloader/downloader-app\n"));
            remove_entry(&path).unwrap();
            assert!(!path.exists());
            // 重复删除不报错
            remove_entry(&path).unwrap();
        }
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use super::*;

    const LABEL: &str = "com.downloader.app";
    const FILE_NAME: &str = "com.downloader.app.plist";

    pub(super) fn entry_path() -> Option<PathBuf> {
        let home = dirs::home_dir()?;
        Some(home.join("Library").join("LaunchAgents").join(FILE_NAME))
    }

    fn xml_escape(s: &str) -> String {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    }

    /// 生成 LaunchAgent plist 内容（登录时自动启动 GUI 进程）
    pub(super) fn plist(exe: &Path) -> String {
        let exe = xml_escape(&exe.to_string_lossy());
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
             <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \
             \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
             <plist version=\"1.0\">\n\
             <dict>\n\
             \t<key>Label</key>\n\t<string>{label}</string>\n\
             \t<key>ProgramArguments</key>\n\t<array>\n\t\t<string>{exe}</string>\n\t</array>\n\
             \t<key>RunAtLoad</key>\n\t<true/>\n\
             \t<key>LimitLoadToSessionType</key>\n\t<string>Aqua</string>\n\
             </dict>\n\
             </plist>\n",
            label = LABEL,
            exe = exe,
        )
    }

    pub(super) fn is_enabled() -> bool {
        entry_path().map(|p| p.is_file()).unwrap_or(false)
    }

    pub(super) fn enable(exe: &Path) -> Result<(), CoreError> {
        let path =
            entry_path().ok_or_else(|| CoreError::Internal("无法定位用户主目录".to_string()))?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&path, plist(exe))?;
        Ok(())
    }

    pub(super) fn disable() -> Result<(), CoreError> {
        let Some(path) = entry_path() else {
            return Ok(());
        };
        match std::fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(CoreError::Io(e.to_string())),
        }
    }
}

#[cfg(target_os = "windows")]
mod windows {
    use super::*;
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    fn reg(args: &[&str]) -> Result<std::process::Output, CoreError> {
        let mut cmd = Command::new("reg");
        cmd.args(args).creation_flags(CREATE_NO_WINDOW);
        cmd.output().map_err(|e| CoreError::Io(e.to_string()))
    }

    pub(super) fn is_enabled() -> bool {
        reg(&["query", RUN_KEY, "/v", APP_NAME])
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    pub(super) fn enable(exe: &Path) -> Result<(), CoreError> {
        let value = format!("\"{}\"", exe.to_string_lossy());
        let out = reg(&[
            "add", RUN_KEY, "/v", APP_NAME, "/t", "REG_SZ", "/d", &value, "/f",
        ])?;
        if out.status.success() {
            Ok(())
        } else {
            Err(CoreError::Io(
                String::from_utf8_lossy(&out.stderr).trim().to_string(),
            ))
        }
    }

    pub(super) fn disable() -> Result<(), CoreError> {
        let out = reg(&["delete", RUN_KEY, "/v", APP_NAME, "/f"])?;
        if out.status.success() || !is_enabled() {
            Ok(())
        } else {
            Err(CoreError::Io(
                String::from_utf8_lossy(&out.stderr).trim().to_string(),
            ))
        }
    }
}

/// 单元测试：仅与平台无关的行为
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_exe_is_absolute() {
        let exe = current_exe().expect("应能获取当前可执行文件");
        assert!(exe.is_absolute());
    }
}
