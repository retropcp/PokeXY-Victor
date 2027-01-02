//! F7 snapshots the last 100 emulator steps. All timings are host timings.
//! Each step also keeps a native 400x240 top-screen image, written as labelled
//! 10-frame collage PNGs alongside the CSVs. No input hooks, filesystem writes
//! or sleeps happen in record(); only the top-screen readback does.
use std::{
    collections::VecDeque,
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::Arc,
    thread::JoinHandle,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use zakuro_common::Screen;
use zakuro_core::{services::hid::InputState, System};
const LIMIT: usize = 100;
const WORDS: usize = 1 + 4096 * 16;
const TILE_WIDTH: usize = 400;
const TILE_HEIGHT: usize = 240;
const COLLAGE_COLS: usize = 2;
const COLLAGE_ROWS: usize = 5;
const FRAMES_PER_COLLAGE: usize = COLLAGE_COLS * COLLAGE_ROWS;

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

struct Shot {
    frame: u64,
    top: Box<[u8]>,
}

#[derive(Default)]
pub struct History {
    frames: VecDeque<Arc<Frame>>,
    shots: VecDeque<Arc<Shot>>,
    job: Option<JoinHandle<io::Result<PathBuf>>>,
}

impl History {
    pub fn reset(&mut self) {
        self.frames.clear();
        self.shots.clear();
    }
    pub fn record(&mut self, id: u64, sys: &mut System, timing: Timing) {
        let gpu = &sys.gpu;
        let a = &gpu.framebuffers[0];
        let b = &gpu.framebuffers[1];
        let mut data = vec![0u32; WORDS];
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
        let shot = Shot {
            frame: id,
            top: capture_top(sys),
        };
        if self.shots.len() == LIMIT {
            self.shots.pop_front();
        }
        self.shots.push_back(Arc::new(shot));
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
        let shots = self.shots.clone();
        match std::thread::Builder::new()
            .name("frame-dump".into())
            .spawn(move || write_dump(&path, &snapshot, &shots))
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

/// Read the top screen at native resolution for the collage tiles.
fn capture_top(sys: &mut System) -> Box<[u8]> {
    let screen = Screen::Top;
    let (width, height) = (screen.width() as usize, screen.height() as usize);
    let source = sys.read_screen(screen);
    let mut out = vec![0u8; TILE_WIDTH * TILE_HEIGHT * 4];
    if source.len() != width * height * 4 {
        return out.into_boxed_slice();
    }
    if width == TILE_WIDTH && height == TILE_HEIGHT {
        out.copy_from_slice(&source);
    } else {
        for y in 0..TILE_HEIGHT {
            let sy = y * height / TILE_HEIGHT;
            for x in 0..TILE_WIDTH {
                let sx = x * width / TILE_WIDTH;
                let src = (sy * width + sx) * 4;
                let dst = (y * TILE_WIDTH + x) * 4;
                out[dst..dst + 4].copy_from_slice(&source[src..src + 4]);
            }
        }
    }
    out.into_boxed_slice()
}

fn glyph(c: char) -> [u8; 7] {
    match c {
        '0' => [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E],
        '1' => [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E],
        '2' => [0x0E, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1F],
        '3' => [0x1F, 0x02, 0x04, 0x02, 0x01, 0x11, 0x0E],
        '4' => [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
        '5' => [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E],
        '6' => [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E],
        '7' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        '8' => [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E],
        '9' => [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C],
        '#' => [0x0A, 0x0A, 0x1F, 0x0A, 0x1F, 0x0A, 0x0A],
        _ => [0; 7],
    }
}

fn draw_label(tile: &mut [u8], label: &str) {
    const SCALE: usize = 1;
    const PAD: usize = 1;
    let glyph_w = 5 * SCALE;
    let gap = SCALE;
    let count = label.chars().count();
    let text_w = count * glyph_w + count.saturating_sub(1) * gap;
    let text_h = 7 * SCALE;
    let box_w = (text_w + PAD * 2).min(TILE_WIDTH);
    let box_h = (text_h + PAD * 2).min(TILE_HEIGHT);
    for y in 0..box_h {
        for x in 0..box_w {
            let at = (y * TILE_WIDTH + x) * 4;
            tile[at..at + 4].copy_from_slice(&[0, 0, 0, 255]);
        }
    }
    for (i, c) in label.chars().enumerate() {
        let base_x = PAD + i * (glyph_w + gap);
        if base_x >= TILE_WIDTH {
            break;
        }
        for (ry, bits) in glyph(c).iter().enumerate() {
            for rx in 0..5 {
                if bits & (1 << (4 - rx)) == 0 {
                    continue;
                }
                for sy in 0..SCALE {
                    let y = PAD + ry * SCALE + sy;
                    if y >= TILE_HEIGHT {
                        continue;
                    }
                    for sx in 0..SCALE {
                        let x = base_x + rx * SCALE + sx;
                        if x >= TILE_WIDTH {
                            continue;
                        }
                        let at = (y * TILE_WIDTH + x) * 4;
                        tile[at..at + 4].copy_from_slice(&[255, 255, 255, 255]);
                    }
                }
            }
        }
    }
}

fn make_collage(shots: &[&Arc<Shot>]) -> Vec<u8> {
    let rows = shots.len().div_ceil(COLLAGE_COLS).max(1);
    let width = COLLAGE_COLS * TILE_WIDTH;
    let height = rows * TILE_HEIGHT;
    let mut sheet = vec![0u8; width * height * 4];
    for pixel in sheet.chunks_exact_mut(4) {
        pixel[3] = 255;
    }
    for (i, shot) in shots.iter().enumerate() {
        let mut tile = shot.top.to_vec();
        draw_label(&mut tile, &format!("#{}", shot.frame));
        let cx = i % COLLAGE_COLS;
        let cy = i / COLLAGE_COLS;
        for y in 0..TILE_HEIGHT {
            let src = y * TILE_WIDTH * 4;
            let dst = ((cy * TILE_HEIGHT + y) * width + cx * TILE_WIDTH) * 4;
            sheet[dst..dst + TILE_WIDTH * 4].copy_from_slice(&tile[src..src + TILE_WIDTH * 4]);
        }
    }
    sheet
}

/// minimal PNG (8-bit RGBA, stored DEFLATE blocks; the zip layer compresses)
fn png_rgba(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    fn crc32(data: &[u8]) -> u32 {
        let mut table = [0u32; 256];
        for (i, entry) in table.iter_mut().enumerate() {
            let mut c = i as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 };
            }
            *entry = c;
        }
        let mut crc = 0xFFFF_FFFFu32;
        for &b in data {
            crc = table[((crc ^ b as u32) & 0xFF) as usize] ^ (crc >> 8);
        }
        !crc
    }
    fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let at = out.len();
        out.extend_from_slice(kind);
        out.extend_from_slice(data);
        let crc = crc32(&out[at..]);
        out.extend_from_slice(&crc.to_be_bytes());
    }
    fn adler32(data: &[u8]) -> u32 {
        let (mut a, mut b) = (1u32, 0u32);
        for &x in data {
            a = (a + x as u32) % 65521;
            b = (b + a) % 65521;
        }
        (b << 16) | a
    }
    let mut raw = Vec::with_capacity((width * 4 + 1) as usize * height as usize);
    let row = (width * 4) as usize;
    for y in 0..height as usize {
        raw.push(0); // filter: none
        raw.extend_from_slice(&rgba[y * row..(y + 1) * row]);
    }
    let mut idat = Vec::with_capacity(raw.len() + raw.len() / 65535 * 5 + 6);
    idat.extend_from_slice(&[0x78, 0x01]); // zlib, fastest/no compression hint
    let mut blocks = raw.chunks(65535).peekable();
    loop {
        let block = blocks.next().unwrap_or(&[]);
        let last = blocks.peek().is_none();
        idat.push(if last { 1 } else { 0 });
        let len = block.len() as u16;
        idat.extend_from_slice(&len.to_le_bytes());
        idat.extend_from_slice(&(!len).to_le_bytes());
        idat.extend_from_slice(block);
        if last {
            break;
        }
    }
    idat.extend_from_slice(&adler32(&raw).to_be_bytes());
    let mut png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]); // 8-bit RGBA
    chunk(&mut png, b"IHDR", &ihdr);
    chunk(&mut png, b"IDAT", &idat);
    chunk(&mut png, b"IEND", &[]);
    png
}

fn write_dump(
    dir: &Path,
    frames: &VecDeque<Arc<Frame>>,
    shots: &VecDeque<Arc<Shot>>,
) -> io::Result<PathBuf> {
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
            .filter(|r| (5..=12).contains(&r[0]))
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
    z.start_file("draws.csv", opt)?;
    writeln!(
        z,
        "frame,kind,seq,object,source,m00,m01,m02,x,m10,m11,m12,y,m20,m21,m22,z"
    )?;
    for f in frames {
        for r in f
            .trace
            .iter()
            .flat_map(|v| v[1..].chunks_exact(16))
            .filter(|r| (13..=17).contains(&r[0]))
        {
            let kind = ["view", "world", "skin", "rigid", "aux"][(r[0] - 13) as usize];
            write!(z, "{},{kind},{},{:08X},{:08X}", f.id, r[3], r[1], r[2])?;
            for &v in &r[4..] {
                write!(z, ",{}", f32::from_bits(v))?;
            }
            writeln!(z)?;
        }
    }
    z.start_file("nodes.csv", opt)?;
    writeln!(
        z,
        "frame,matrix_kind,seq,node,type,m00,m01,m02,x,m10,m11,m12,y,m20,m21,m22,z"
    )?;
    for f in frames {
        for r in f
            .trace
            .iter()
            .flat_map(|v| v[1..].chunks_exact(16))
            .filter(|r| r[0] == 18 || r[0] == 19)
        {
            let kind = if r[0] == 18 { "world" } else { "local" };
            write!(
                z,
                "{},{kind},{},{:08X},{:08X}",
                f.id, r[3], r[1], r[2]
            )?;
            for &v in &r[4..] {
                write!(z, ",{}", f32::from_bits(v))?;
            }
            writeln!(z)?;
        }
    }
    z.start_file("node_meta.csv", opt)?;
    writeln!(
        z,
        "frame,seq,node,type,flags,f78,f84,list,list_count,list_array,f40,f178,f148,f14c,f150,f154"
    )?;
    for f in frames {
        for r in f
            .trace
            .iter()
            .flat_map(|v| v[1..].chunks_exact(16))
            .filter(|r| r[0] == 20)
        {
            write!(z, "{},{},{:08X},{:08X}", f.id, r[3], r[1], r[2])?;
            for &v in &r[4..] {
                write!(z, ",{v:08X}")?;
            }
            writeln!(z)?;
        }
    }
    z.start_file("effects.csv", opt)?;
    writeln!(
        z,
        "frame,seq,node,curve,time,slot,map,resource,slot_time,slot_scale,slot_type,slot_w4,slot_wc,slot_w18,slot_w20,slot_w34"
    )?;
    for f in frames {
        for r in f
            .trace
            .iter()
            .flat_map(|v| v[1..].chunks_exact(16))
            .filter(|r| r[0] == 21)
        {
            write!(
                z,
                "{},{},{:08X},{:08X},{},{:08X},{:08X},{:08X},{},{},{:08X},{:08X},{:08X},{:08X},{:08X},{:08X}",
                f.id,
                r[3],
                r[1],
                r[2],
                f32::from_bits(r[4]),
                r[5],
                r[6],
                r[7],
                f32::from_bits(r[8]),
                f32::from_bits(r[9]),
                r[10],
                r[11],
                r[12],
                r[13],
                r[14],
                r[15],
            )?;
        }
    }
    z.start_file("effect_matrices.csv", opt)?;
    writeln!(
        z,
        "frame,stage,seq,node,curve,m00,m01,m02,x,m10,m11,m12,y,m20,m21,m22,z"
    )?;
    for f in frames {
        for r in f
            .trace
            .iter()
            .flat_map(|v| v[1..].chunks_exact(16))
            .filter(|r| r[0] == 22 || r[0] == 23)
        {
            let stage = if r[0] == 22 { "before" } else { "after" };
            write!(
                z,
                "{},{stage},{},{:08X},{:08X}",
                f.id, r[3], r[1], r[2]
            )?;
            for &v in &r[4..] {
                write!(z, ",{}", f32::from_bits(v))?;
            }
            writeln!(z)?;
        }
    }
    z.start_file("submits.csv", opt)?;
    writeln!(
        z,
        "frame,kind,seq,object,type,arg1,arg2,arg3,flags,f78,f84,f40,f178,list,list_count,w8c0,wbc0"
    )?;
    for f in frames {
        for r in f
            .trace
            .iter()
            .flat_map(|v| v[1..].chunks_exact(16))
            .filter(|r| r[0] == 24 || r[0] == 25)
        {
            let kind = if r[0] == 24 { "regular" } else { "skinned" };
            write!(z, "{},{kind},{},{:08X},{:08X}", f.id, r[3], r[1], r[2])?;
            for &v in &r[4..] {
                write!(z, ",{v:08X}")?;
            }
            writeln!(z)?;
        }
    }
    let collage_count = shots.len().div_ceil(FRAMES_PER_COLLAGE);
    z.start_file("about.txt", opt)?;
    writeln!(
        z,
        "PokeXY-Victor frame dump v2\nGame {:016X}\nBuild {}\n{} frames, #{} through #{}\n{} collages under collages/ ({} top-screen frames, {FRAMES_PER_COLLAGE} per collage)\n",
        last.program,
        zakuro_core::recompiled::BUILD_STAMP,
        frames.len(),
        first.id,
        last.id,
        collage_count,
        shots.len(),
    )?;
    z.write_all(include_bytes!("frame_format.txt"))?;
    let shot_slice: Vec<&Arc<Shot>> = shots.iter().collect();
    for page in shot_slice.chunks(FRAMES_PER_COLLAGE) {
        let first = page.first().unwrap().frame;
        let last = page.last().unwrap().frame;
        let rows = page.len().div_ceil(COLLAGE_COLS).max(1);
        let rgba = make_collage(page);
        z.start_file(
            format!("collages/frames-{first:06}-{last:06}.png"),
            opt,
        )?;
        z.write_all(&png_rgba(
            (COLLAGE_COLS * TILE_WIDTH) as u32,
            (rows * TILE_HEIGHT) as u32,
            &rgba,
        ))?;
    }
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
        let mut sys = System::new(Default::default());
        let root = std::env::temp_dir().join(format!("victor-frame-test-{}", std::process::id()));
        let start = Instant::now();
        for i in 1..=605 {
            let mut t = Timing::new(start + Duration::from_millis(16 * i), 60, false);
            if i % 2 == 0 {
                t.present = "submitted";
                t.present_at = Some(t.start + Duration::from_millis(5));
            }
            h.record(i, &mut sys, t);
        }
        assert_eq!(h.frames.len(), 100);
        assert_eq!(h.shots.len(), 100);
        assert_eq!(h.frames.front().unwrap().id, 506);
        let path = write_dump(&root, &h.frames, &h.shots).unwrap();
        h.reset();
        assert!(h.frames.is_empty());
        assert!(h.shots.is_empty());
        {
            let mut zip = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
            assert_eq!(zip.len(), 20);
            let mut names = Vec::new();
            for i in 0..zip.len() {
                names.push(zip.by_index(i).unwrap().name().to_string());
            }
            assert!(names.contains(&"collages/frames-000506-000515.png".to_string()));
            assert!(names.contains(&"collages/frames-000596-000605.png".to_string()));
            assert!(names.contains(&"draws.csv".to_string()));
            assert!(names.contains(&"nodes.csv".to_string()));
            assert!(names.contains(&"node_meta.csv".to_string()));
            assert!(names.contains(&"effects.csv".to_string()));
            assert!(names.contains(&"effect_matrices.csv".to_string()));
            assert!(names.contains(&"submits.csv".to_string()));
            let mut png = Vec::new();
            zip.by_name("collages/frames-000506-000515.png")
                .unwrap()
                .read_to_end(&mut png)
                .unwrap();
            assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
            assert_eq!(u32::from_be_bytes(png[16..20].try_into().unwrap()), 800);
            assert_eq!(u32::from_be_bytes(png[20..24].try_into().unwrap()), 1200);
            let mut csv = String::new();
            zip.by_name("frames.csv")
                .unwrap()
                .read_to_string(&mut csv)
                .unwrap();
            assert_eq!(csv.lines().count(), 101);
            let columns = csv.lines().next().unwrap().split(',').count();
            assert!(csv.lines().all(|line| line.split(',').count() == columns));
            assert_eq!(csv.lines().nth(3).unwrap().split(',').nth(8), Some("32000"));
            assert!(csv.lines().last().unwrap().starts_with("605,"));
        }
        std::fs::remove_file(path).unwrap();
    }
}
