// Build startup pipelines with the installed renderer and driver. Never feed
// synthetic input to the player's save or to a visible game window.
use std::{fs, io, path::Path, process::Command, sync::atomic::{AtomicBool, Ordering}, time::{Duration, Instant}};

pub(crate) fn run(root: &Path, rom: &Path, stop: &AtomicBool) -> io::Result<()> {
    let cache = root.join("extracted/cache");
    fs::create_dir_all(&cache)?;
    let clock = zakuro_core::memory::config::host_clock();
    let scratch = cache.join(format!("warmup-{}-{clock}", std::process::id()));
    fs::create_dir(&scratch)?;
    let start = Instant::now();
    let result = (|| {
        let replay = scratch.join("startup.txt");
        let mut lines = format!("clock {clock}\n");
        // Drive the isolated first-run flow through the name screen and
        // the field demo. Continue past it to warm the indoor pipelines.
        for f in (240..3500).step_by(45).chain((3510..5100).step_by(45)).chain((5100..6500).step_by(40)) {
            let buttons = match f {
                3510..5100 => match (f - 3510) / 45 % 8 {
                    1 => "10",
                    3 => "8",
                    _ => "1",
                },
                _ => "1",
            };
            lines.push_str(&format!("{f} {buttons} 0 0 -1 -1\n{} 0 0 0 -1 -1\n", f + 6));
        }
        fs::write(&replay, lines)?;
        let mut command = Command::new(std::env::current_exe()?);
        command.arg(rom).args(["--headless", "6500", "--mute", "--data"]).arg(&scratch)
            .env("VICTOR_TEST_HZ", "60").env("ZAKURO_REPLAY", replay).env_remove("ZAKURO_RECORD").env("RUST_LOG","info,cranelift_jit=warn");
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08004000);
        }
        log::info!("Preparing startup code and GPU pipelines with isolated save data");
        let mut child = command.spawn()?;
        loop {
            if let Some(status) = child.try_wait()? {
                if !status.success() { return Err(io::Error::other(status.to_string())); }
                log::info!("Startup cache prepared in {:.1?}",start.elapsed());
                return Ok(());
            }
            if stop.load(Ordering::Relaxed) || start.elapsed() > Duration::from_secs(300) {
                let _ = child.kill();
                let _ = child.wait();
                return Err(io::Error::other("cancelled or timed out"));
            }
            std::thread::sleep(Duration::from_millis(150));
        }
    })();
    let _ = fs::copy(scratch.join("logs/xy-victor.log"), root.join("logs/startup-cache.log"));
    let _ = fs::remove_dir_all(&scratch);
    result
}
