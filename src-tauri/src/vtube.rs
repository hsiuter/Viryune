// Only report presence. Never send the process list to the WebView.
#[cfg(windows)]
pub fn running() -> Result<bool, String> {
    use std::{os::windows::process::CommandExt, process::Command};
    let system = std::env::var_os("SystemRoot").ok_or("Missing SystemRoot")?;
    let result = Command::new(std::path::PathBuf::from(system).join("System32/tasklist.exe"))
        .args(["/FI", "IMAGENAME eq VTube Studio.exe", "/FO", "CSV", "/NH"])
        .creation_flags(0x08000000)
        .output()
        .map_err(|e| e.to_string())?;
    if !result.status.success() {
        return Err("tasklist failed".into());
    }
    Ok(matches_vtube(&String::from_utf8_lossy(&result.stdout)))
}

#[cfg(not(windows))]
pub fn running() -> Result<bool, String> {
    Err("Windows only".into())
}

fn matches_vtube(csv: &str) -> bool {
    csv.lines().any(|line| {
        line.split(',')
            .next()
            .unwrap_or_default()
            .trim_matches('"')
            .eq_ignore_ascii_case("VTube Studio.exe")
    })
}

#[test]
fn check_names() {
    assert!(matches_vtube("\"VTube Studio.exe\",\"123\""));
    assert!(!matches_vtube("\"VTube Studio.exe.bak\",\"123\""));
    assert!(!matches_vtube("INFO: no tasks"));
}
