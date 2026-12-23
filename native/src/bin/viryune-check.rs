use std::{
    io::{self, Write},
    thread,
    time::Duration,
};
use viryune_native::{audio, spout};

fn ask(msg: &str) -> String {
    print!("{msg} ");
    io::stdout().flush().unwrap();
    let mut line = String::new();
    io::stdin().read_line(&mut line).unwrap();
    line.trim().to_owned()
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let senders = spout::senders();
    let outputs = audio::outputs();
    if std::env::args().any(|s| s == "--check") {
        println!(
            "Spout: {}, windows: {}, audio outputs: {}",
            senders.len(),
            audio::games()?.len(),
            outputs?.len()
        );
        return Ok(());
    }
    println!("Viryune Studio | Windows 原生測試工具\n1   Spout2 透明度\n2   獨立遊戲音訊");
    match ask("選擇測試項目，直接 Enter 離開").as_str() {
        "1" => {
            for (i, name) in senders.iter().enumerate() {
                println!("{}   {name}", i + 1)
            }
            let input = ask("輸入編號或 Spout 發送端名稱");
            let name = input
                .parse::<usize>()
                .ok()
                .and_then(|i| i.checked_sub(1))
                .and_then(|i| senders.get(i))
                .unwrap_or(&input);
            let mut receiver = spout::Receiver::open(name)?;
            let mut count = 0;
            for _ in 0..40 {
                let data = receiver.frame()?;
                if data.is_empty() {
                    continue;
                }
                count += 1;
                let width = u32::from_le_bytes(data[..4].try_into()?);
                let height = u32::from_le_bytes(data[4..8].try_into()?);
                let mut values = [0usize; 3];
                for alpha in data[15..].iter().step_by(4) {
                    values[match alpha {
                        0 => 0,
                        255 => 2,
                        _ => 1,
                    }] += 1;
                }
                let percent = 100.0 / (width * height) as f64;
                print!(
                    "\r{width} × {height}    透明 {:.1}%    半透明 {:.1}%    不透明 {:.1}%    ",
                    values[0] as f64 * percent,
                    values[1] as f64 * percent,
                    values[2] as f64 * percent
                );
                io::stdout().flush()?;
                thread::sleep(Duration::from_millis(100));
            }
            if count == 0 {
                return Err("未收到畫面".into());
            }
            println!("\n收到 {count} 幀。若不透明為 100%，請確認 VTube Studio 透明背景設定。");
        }
        "2" => {
            let pid = loop {
                for (pid, title) in audio::games()? {
                    println!("{pid}   {}", title.replace(char::is_control, " "))
                }
                let input = ask("輸入遊戲 PID，或按 R 再按 Enter 重新整理");
                if input.eq_ignore_ascii_case("r") {
                    continue;
                }
                break input.parse()?;
            };
            let outputs = outputs.unwrap_or_default();
            for (i, (_, name)) in outputs.iter().enumerate() {
                println!("{}   {name}", i + 1)
            }
            let choice = ask("按 Enter 只看音量，或輸入轉送裝置編號。請勿選遊戲正在使用的耳機。");
            let endpoint = if choice.is_empty() {
                String::new()
            } else {
                outputs
                    .get(choice.parse::<usize>()?.checked_sub(1).ok_or("無效編號")?)
                    .ok_or("無效編號")?
                    .0
                    .clone()
            };
            let session = audio::Session::start(pid, endpoint, 80)?;
            println!("按 Enter 停止。轉送音量預設 80%。");
            let stop = thread::spawn(|| {
                let _ = io::stdin().read_line(&mut String::new());
            });
            while !stop.is_finished() {
                let (ready, peak, dropped) = session.poll(80)?;
                if ready {
                    print!(
                        "\r峰值 {:6.1} dBFS    略過封包 {dropped}    ",
                        20.0 * (peak as f32 / 32768.).log10()
                    );
                    io::stdout().flush()?
                }
                thread::sleep(Duration::from_millis(100));
            }
        }
        _ => return Ok(()),
    }
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        eprintln!("測試未完成：{e}");
        if std::env::args().len() > 1 {
            std::process::exit(1)
        }
    }
    if std::env::args().len() == 1 {
        ask("按 Enter 關閉");
    }
}
