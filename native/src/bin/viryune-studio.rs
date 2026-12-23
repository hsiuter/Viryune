//! Standalone loopback host for the same Vue UI and Panel used by Tauri.
use std::{
    io::{self, Read, Write},
    net::TcpListener,
    time::Duration,
};
use viryune_native::output::panel::Panel;
use windows::{
    core::{w, GUID, HSTRING},
    Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOW},
};
const PAGE: &str = include_str!("../../../dist/preview.html");
fn reply(s: &mut impl Write, status: &str, mime: &str, body: &str) -> io::Result<()> {
    write!(s,"HTTP/1.1 {status}\r\nConnection: close\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\nContent-Security-Policy: default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; connect-src 'self'; img-src data:; frame-ancestors 'none'; base-uri 'none'\r\nContent-Type: {mime}; charset=utf-8\r\nContent-Length: {}\r\n\r\n{body}",body.len())
}
fn handle(mut s: impl Read + Write, host: &str, key: &str, panel: &Panel) -> io::Result<bool> {
    let mut buf = [0u8; 16384];
    let mut n = 0;
    let end = loop {
        let read = s.read(&mut buf[n..])?;
        if read == 0 {
            return Ok(false);
        }
        n += read;
        if let Some(i) = buf[..n].windows(4).position(|w| w == b"\r\n\r\n") {
            break i + 4;
        }
    };
    let header = String::from_utf8_lossy(&buf[..end]);
    let field = |k: &str| {
        header
            .lines()
            .filter_map(|l| l.split_once(':'))
            .find(|(name, _)| name.eq_ignore_ascii_case(k))
            .map(|(_, v)| v.trim())
    };
    let route = header.lines().next();
    let plain = "text/plain";
    if field("Host") == Some(host) && route == Some("GET / HTTP/1.1") {
        reply(&mut s, "200 OK", "text/html", PAGE)?;
    } else if field("Host") == Some(host)
        && route == Some("POST /control HTTP/1.1")
        && field("Origin") == Some(format!("http://{host}").as_str())
        && field("X-Viryune-Key") == Some(key)
    {
        let len = field("Content-Length")
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(0);
        if len == 0 || len > 4096 || end + len > buf.len() {
            return Ok(false);
        }
        if n < end + len {
            s.read_exact(&mut buf[n..end + len])?
        }
        let msg = std::str::from_utf8(&buf[end..end + len]).unwrap_or("");
        if msg == "quit" {
            let _ = panel.request("stop");
            reply(&mut s, "200 OK", plain, "bye")?;
            return Ok(true);
        }
        match panel.request(msg) {
            Ok(data) => reply(&mut s, "200 OK", plain, &data)?,
            Err(e) => reply(&mut s, "400 Bad Request", plain, &e)?,
        }
    } else {
        reply(&mut s, "403 Forbidden", plain, "Forbidden")?
    }
    Ok(false)
}
fn open_panel(url: &str) {
    if !std::env::args().any(|arg| arg == "--browser") {
        for base in ["ProgramFiles(x86)", "ProgramFiles"] {
            let Some(dir) = std::env::var_os(base) else {
                continue;
            };
            let edge = std::path::PathBuf::from(dir).join(r"Microsoft\Edge\Application\msedge.exe");
            if edge.is_file()
                && std::process::Command::new(edge)
                    .arg(format!("--app={url}"))
                    .arg("--window-size=1180,880")
                    .spawn()
                    .is_ok()
            {
                return;
            }
        }
    }
    unsafe {
        ShellExecuteW(None, w!("open"), &HSTRING::from(url), None, None, SW_SHOW);
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    let host = listener.local_addr()?.to_string();
    let key = format!("{:032x}", GUID::new()?.to_u128());
    let url = format!("http://{host}/#studio={key}");
    let panel = Panel::default();
    println!("Viryune Studio 1.0.0-rc.1   |   保持此視窗開啟。關閉後會停止輸出。\n若需重開面板，請在本機瀏覽器開啟下方私人連結，請勿分享此終端機。\n{url}");
    if !std::env::args().any(|s| s == "--no-browser") {
        open_panel(&url);
    }
    for socket in listener.incoming().flatten() {
        socket.set_read_timeout(Some(Duration::from_secs(2)))?;
        socket.set_write_timeout(Some(Duration::from_secs(2)))?;
        if handle(socket, &host, &key, &panel).unwrap_or(false) {
            break;
        }
    }
    Ok(())
}
#[test]
fn control_channel() {
    use std::io::Cursor;
    let panel = Panel::default();
    let exchange = |request: String| {
        let size = request.len();
        let mut stream = Cursor::new(request.into_bytes());
        handle(&mut stream, "127.0.0.1:1234", "secret", &panel).unwrap();
        String::from_utf8(stream.into_inner()[size..].to_vec()).unwrap()
    };
    let post = |key: &str, cmd: &str| {
        format!("POST /control HTTP/1.1\r\nHost: 127.0.0.1:1234\r\nOrigin: http://127.0.0.1:1234\r\nX-Viryune-Key: {key}\r\nContent-Length: {}\r\n\r\n{cmd}",cmd.len())
    };
    assert!(exchange("GET / HTTP/1.1\r\nHost: 127.0.0.1:1234\r\n\r\n".into()).contains("直播來源"));
    assert!(exchange(post("wrong", "list")).contains("403 Forbidden"));
    assert!(
        exchange(post("secret", "list").replace("Origin: http", "Origin: https"))
            .contains("403 Forbidden")
    );
    assert!(exchange(post("secret", "list")).contains("window\t"));
    assert!(exchange(post("secret", "status")).ends_with("idle"));
    let data = exchange(post("secret", "resources"));
    let fields: Vec<_> = data.split("\r\n\r\n").last().unwrap().split('\t').collect();
    assert_eq!(fields.len(), 3);
    assert!(fields[1].parse::<usize>().unwrap() > 0);
    assert!(exchange(post("secret", "start\n0:0\n\noff\n80\nno")).contains("400 Bad Request"));
    assert!(exchange(post("secret", "quit")).ends_with("bye"));
}
