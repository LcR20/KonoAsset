use std::path::PathBuf;

use tauri::AppHandle;
#[cfg(not(feature = "e2e"))]
pub(crate) fn beta_profile() -> tauri::Result<PathBuf> {
    let mut path = std::env::current_exe()?;
    path.set_file_name("test-profile");
    Ok(path)
}

pub fn local_data_dir(app: &AppHandle) -> tauri::Result<PathBuf> {
    #[cfg(feature = "e2e")]
    {
        let _ = app;
        Ok(crate::e2e::root().join("app"))
    }
    #[cfg(not(feature = "e2e"))]
    {
        let _ = app;
        Ok(beta_profile()?.join("app"))
    }
}

pub fn log_dir(app: &AppHandle) -> tauri::Result<PathBuf> {
    #[cfg(feature = "e2e")]
    {
        let _ = app;
        Ok(crate::e2e::root().join("logs"))
    }
    #[cfg(not(feature = "e2e"))]
    {
        let _ = app;
        Ok(beta_profile()?.join("logs"))
    }
}
