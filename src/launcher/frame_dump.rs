//! F7 snapshots the last 600 emulator steps. All timings are host timings.
//! No screen readback, input hooks, filesystem writes or sleeps in record().
use std::{
    collections::VecDeque,
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::Arc,
    thread::JoinHandle,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use zakuro_core::{services::hid::InputState, System};
const LIMIT: usize = 600;
const WORDS: usize = 1 + 384 * 16;

pub struct Timing {
    start: Instant,
    hz: u64,
    fast: bool,
    pub backend: &'static str,
    pub emulation: Duration,
    pub presenter: Duration,
    pub present_at: Option<Instant>,
    pub present: &'static str,
    pub waits: bool,
    pub behind: bool,
}
impl Timing {
    pub fn new(start: Instant, hz: u64, fast: bool) -> Self {
        Self {
            start,
            hz,
            fast,
            backend: "none",
            emulation: Duration::ZERO,
            presenter: Duration::ZERO,
            present_at: None,
            present: "skipped",
            waits: false,
            behind: false,
        }
    }
}

struct Frame {
    id: u64,
    guest: u64,
    timing: Timing,
    dt: f32,
    cycles: u64,
    counters: [u64; 11],
    clock: [u32; 9],
    screens: [u32; 6],
    scale: u32,
    input: InputState,
    program: u64,
    threads: usize,
    modules: String,
    trace: Option<Box<[u32]>>,
}

#[derive(Default)]
pub struct History {
    frames: VecDeque<Arc<Frame>>,
    job: Option<JoinHandle<io::Result<PathBuf>>>,
}

impl History {
    pub fn reset(&mut self) {
        self.frames.clear();
    }
    pub fn record(&mut self, id: u64, sys: &System, timing: Timing) {
        let gpu = &sys.gpu;
        let a = &gpu.framebuffers[0];
        let b = &gpu.framebuffers[1];
        let mut data = [0u32; WORDS];
        let trace = sys
            .recompiled
            .as_ref()
            .and_then(|lib| lib.victor_frame(&mut data))
            .map(|len| Box::from(&data[..len]));
        let mut clock = [0; 9];
        if zakuro_core::xy_patch::is_pokemon_xy(sys) {
            for (i, x) in clock.iter_mut().enumerate() {
                *x = sys
                    .memory
                    .plain_read32(zakuro_core::xy_patch::DT_STATE_VA + 4 * i as u32)
                    .unwrap_or(0);
            }
        }
        let frame = Frame {
            id,
            guest: sys.frames,
            timing,
            dt: sys.frame_dt(),
            cycles: sys.cpu.cycles,
            clock,
            trace,
            counters: [
                sys.top_swaps(),
                gpu.draw_calls,
                gpu.vertices_drawn,
                gpu.command_lists,
                gpu.transfers,
                gpu.fills,
                gpu.busy.as_micros() as u64,
                sys.recompiled_instructions,
                sys.interpreted_instructions,
                sys.recompiled.as_ref().map_or(0, |l| l.fallbacks()),
                sys.recompiled.as_ref().map_or(0, |l| l.in_place()),
            ],
            screens: [
                a.address_left(),
                a.active,
                a.format,
                b.address_left(),
                b.active,
                b.format,
            ],
            scale: gpu.scale(),
            input: sys.services.hid.input,
            program: sys.title.as_ref().map_or(0, |t| t.program_id()),
            threads: sys.kernel.live_thread_count() as usize,
            modules: sys
                .cro
                .modules
                .iter()
                .map(|m| m.name.as_str())
                .collect::<Vec<_>>()
                .join("|"),
        };
        if self.frames.len() == LIMIT {
            self.frames.pop_front();
        }
        self.frames.push_back(Arc::new(frame));
    }
    pub fn save(&mut self, root: &Path) -> String {
        if self.job.is_some() {
            return "Frame dump in progress".into();
        }
        let Some(last) = self.frames.back() else {
            return "No frames yet".into();
        };
        let id = last.id;
        let path = root.join("frame-dumps");
        let snapshot = self.frames.clone();
        match std::thread::Builder::new()
            .name("frame-dump".into())
            .spawn(move || write_dump(&path, &snapshot))
        {
            Ok(job) => {
                self.job = Some(job);
                format!("Saving {} frames through #{id}", self.frames.len())
            }
            Err(e) => format!("Frame dump failed — {e}"),
        }
    }
    pub fn poll(&mut self) -> Option<String> {
        if self.job.as_ref()?.is_finished() {
            self.finish()
        } else {
            None
        }
    }
    pub fn finish(&mut self) -> Option<String> {
        let result = self
            .job
            .take()?
            .join()
            .unwrap_or_else(|_| Err(io::Error::other("dump writer stopped")));
        let message = match result {
            Ok(p) => {
                log::info!("Frame dump saved to {}", p.display());
                format!("Saved frame-dumps/{}", p.file_name()?.to_string_lossy())
            }
            Err(e) => {
                log::error!("Frame dump failed: {e}");
                format!("Frame dump failed — {e}")
            }
        };
        Some(message)
    }
}
impl Drop for History {
    fn drop(&mut self) {
        let _ = self.finish();
    }
}

fn write_dump(dir: &Path, frames: &VecDeque<Arc<Frame>>) -> io::Result<PathBuf> {
    fs::create_dir_all(dir)?;
    let first = frames
        .front()
        .ok_or_else(|| io::Error::other("empty history"))?;
    let last = frames.back().unwrap();
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let path = dir.join(format!("frames-{stamp}-{}.zip", last.id));
    let tmp = path.with_extension("partial");
    let file = OpenOptions::new().write(true).create_new(true).open(&tmp)?;
    let mut z = zip::ZipWriter::new(io::BufWriter::new(file));
    let opt = zip::write::FileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .compression_level(Some(1));
    z.start_file("frames.csv", opt)?;
    writeln!(z,"frame,guest_frame,start_us,interval_us,scheduled_hz,dt_ms,emulation_us,present_at_us,present_interval_us,presenter_us,result,behind,waits_display,fast,backend,guest_cycles,clock_cycles,epoch,mask,logic_due,swaps_total,swaps,draws,vertices,command_lists,transfers,fills,gpu_busy_us,recompiled,interpreted,fallbacks,in_place,top_address,top_index,top_format,bottom_address,bottom_index,bottom_format,scale,buttons,circle_x,circle_y,cstick_x,cstick_y,touch_x,touch_y,tilt_x,tilt_y,threads,modules,native_records,dropped_records")?;
    let mut previous: Option<&Frame> = None;
    let mut prev_present = None;
    for f in frames {
        let t = &f.timing;
        let elapsed = |at: Instant| at.saturating_duration_since(first.timing.start).as_micros();
        let interval = previous
            .map(|p| {
                t.start
                    .saturating_duration_since(p.timing.start)
                    .as_micros()
                    .to_string()
            })
            .unwrap_or_default();
        let at = t
            .present_at
            .map(|at| elapsed(at).to_string())
            .unwrap_or_default();
        let mut cadence = String::new();
        if t.present == "submitted" {
            if let Some(at) = t.present_at {
                if let Some(prev) = prev_present {
                    cadence = at.saturating_duration_since(prev).as_micros().to_string();
                }
                prev_present = Some(at);
            }
        }
        write!(
            z,
            "{},{},{},{interval},{},{:.6},{},{at},{cadence},{},{},{},{},{},{},{},",
            f.id,
            f.guest,
            elapsed(t.start),
            t.hz,
            f.dt * 1000.,
            t.emulation.as_micros(),
            t.presenter.as_micros(),
            t.present,
            t.behind,
            t.waits,
            t.fast,
            t.backend,
            f.cycles
        )?;
        if f.clock[5] == 0x58594454 {
            write!(
                z,
                "{},{:08X},{},{},",
                f.clock[6] as u64 | ((f.clock[7] as u64) << 32),
                f.clock[8],
                f.clock[4],
                f.clock[4] & 1
            )?;
        } else {
            write!(z, ",,,,")?;
        }
        write!(z, "{}", f.counters[0])?;
        for (i, n) in f.counters.iter().enumerate() {
            write!(z, ",")?;
            if let Some(delta) = previous.and_then(|p| n.checked_sub(p.counters[i])) {
                write!(z, "{delta}")?;
            }
        }
        for n in f.screens {
            write!(z, ",{n}")?;
        }
        let i = &f.input;
        let (x, y) = i.touch.map_or((-1, -1), |(x, y)| (x as i32, y as i32));
        let names = f.modules.replace(
            |c: char| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '|')),
            "_",
        );
        write!(
            z,
            ",{},{:08X},{},{},{},{},{x},{y},{},{},{},{names}",
            f.scale,
            i.buttons.bits(),
            i.circle_x,
            i.circle_y,
            i.c_stick_x,
            i.c_stick_y,
            i.tilt[0],
            i.tilt[1],
            f.threads
        )?;
        if let Some(rows) = &f.trace {
            writeln!(z, ",{},{}", rows.len() / 16, rows[0])?;
        } else {
            writeln!(z, ",,")?;
        }
        previous = Some(f);
    }
    z.start_file("transforms.csv", opt)?;
    writeln!(
        z,
        "frame,kind,object,source,calls,m00,m01,m02,x,m10,m11,m12,y,m20,m21,m22,z"
    )?;
    for f in frames {
        for r in f
            .trace
            .iter()
            .flat_map(|v| v[1..].chunks_exact(16))
            .filter(|r| r[0] <= 4)
        {
            let kind = ["unknown", "view", "world", "skin", "rigid"][r[0] as usize];
            write!(z, "{},{kind},{:08X},{:08X},{}", f.id, r[1], r[2], r[3])?;
            for &v in &r[4..] {
                write!(z, ",{}", f32::from_bits(v))?;
            }
            writeln!(z)?;
        }
    }
    z.start_file("evaluators.csv", opt)?;
    writeln!(z, "frame,kind,object,source,calls,value,step,extra_pass")?;
    for f in frames {
        for r in f
            .trace
            .iter()
            .flat_map(|v| v[1..].chunks_exact(16))
            .filter(|r| r[0] > 4)
        {
            let kind = match r[0] {
                5 => "clip",
                6 => "lens",
                7 => "follow",
                8 => "override",
                9 => "model",
                10 => "logic",
                11 => "secondary",
                12 => "cue",
                _ => "other",
            };
            writeln!(
                z,
                "{},{kind},{:08X},{:08X},{},{},{},{}",
                f.id,
                r[1],
                r[2],
                r[3],
                f32::from_bits(r[4]),
                f32::from_bits(r[5]),
                r[6]
            )?;
        }
    }
    z.start_file("about.txt", opt)?;
    writeln!(
        z,
        "PokeXY-Victor frame dump v1\nGame {:016X}\nBuild {}\n{} frames, #{} through #{}\n",
        last.program,
        zakuro_core::recompiled::BUILD_STAMP,
        frames.len(),
        first.id,
        last.id
    )?;
    z.write_all(include_bytes!("frame_format.txt"))?;
    z.finish()?.flush()?;
    drop(z);
    fs::rename(tmp, &path)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    #[test]
    fn frame_dump_retains_only_completed_steps_and_writes_the_snapshot() {
        let mut h = History::default();
        let sys = System::new(Default::default());
        let root = std::env::temp_dir().join(format!("victor-frame-test-{}", std::process::id()));
        let start = Instant::now();
        for i in 1..=605 {
            let mut t = Timing::new(start + Duration::from_millis(16 * i), 60, false);
            if i % 2 == 0 {
                t.present = "submitted";
                t.present_at = Some(t.start + Duration::from_millis(5));
            }
            h.record(i, &sys, t);
        }
        assert_eq!(h.frames.len(), 600);
        assert_eq!(h.frames.front().unwrap().id, 6);
        let path = write_dump(&root, &h.frames).unwrap();
        h.reset();
        assert!(h.frames.is_empty());
        {
            let mut zip = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
            assert_eq!(zip.len(), 4);
            let mut csv = String::new();
            zip.by_name("frames.csv")
                .unwrap()
                .read_to_string(&mut csv)
                .unwrap();
            assert_eq!(csv.lines().count(), 601);
            let columns = csv.lines().next().unwrap().split(',').count();
            assert!(csv.lines().all(|line| line.split(',').count() == columns));
            assert_eq!(csv.lines().nth(3).unwrap().split(',').nth(8), Some("32000"));
            assert!(csv.lines().last().unwrap().starts_with("605,"));
        }
        std::fs::remove_file(path).unwrap();
    }
}
