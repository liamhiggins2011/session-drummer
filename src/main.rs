// no console window behind the app on Windows (release builds)
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod demo;
mod describe;
mod dialog;
mod drummap;
mod engine;
mod player;
mod groove;
mod listen;
mod midifile;
mod samples;
mod softrender;
mod synth;
mod ui;
#[cfg(test)]
mod ui_tests;

pub use eframe::egui;
use engine::Engine;
use groove::*;
use ui::{default_song, style, App};
use std::sync::Arc;
use std::time::Duration;

/// The standalone window: the drummer plus remembering the song between launches.
struct Window {
    app: App,
    /// The song as last written to disk, and when we last looked for changes.
    saved: String,
    checked: std::time::Instant,
}

/// Where the standalone app keeps the song you were working on.
fn session_file() -> Option<std::path::PathBuf> {
    let home = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")).ok()?;
    Some(std::path::Path::new(&home).join(".config").join("session-drummer").join("session.json"))
}

impl Window {
    fn new(mut app: App) -> Window {
        let mut saved = String::new();
        if app.shot.is_none()
            && let Some(json) = session_file().and_then(|f| std::fs::read_to_string(f).ok()) {
                match serde_json::from_str::<ui::Saved>(&json) {
                    Ok(s) => {
                        app.restore(&s);
                        saved = json;
                    }
                    Err(e) => eprintln!("couldn't read the last session, starting fresh: {e}"),
                }
            }
        Window { app, saved, checked: std::time::Instant::now() }
    }

    /// Write the song to disk when it changed (checked about once a second).
    fn autosave(&mut self, force: bool) {
        if self.app.shot.is_some() || (!force && self.checked.elapsed() < Duration::from_secs(1)) {
            return;
        }
        self.checked = std::time::Instant::now();
        let Ok(json) = serde_json::to_string(&self.app.save()) else { return };
        if json == self.saved {
            return;
        }
        if let Some(f) = session_file() {
            let _ = std::fs::create_dir_all(f.parent().unwrap());
            // write then rename, so a crash mid-write can't leave half a file
            let tmp = f.with_extension("json.tmp");
            if std::fs::write(&tmp, &json).and_then(|_| std::fs::rename(&tmp, &f)).is_ok() {
                self.saved = json;
            }
        }
    }
}

impl eframe::App for Window {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.app.update(ctx, frame);
        if ctx.input(|i| i.viewport().close_requested()) {
            self.autosave(true);
        } else {
            self.autosave(false);
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.draw(ctx);
        if let Some(path) = self.shot.clone() {
            self.frames += 1;
            ctx.request_repaint();
            if self.frames >= 120 && !self.shot_sent {
                self.shot_sent = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
            }
            let img = ctx.input(|i| {
                i.raw.events.iter().find_map(|e| match e {
                    egui::Event::Screenshot { image, .. } => Some(image.clone()),
                    _ => None,
                })
            });
            if let Some(image) = img {
                match save_png(&path, &image) {
                    Ok(_) => std::process::exit(0),
                    Err(e) => {
                        eprintln!("screenshot failed: {e}");
                        std::process::exit(1);
                    }
                }
            }
        }
    }
}

fn save_png(path: &str, image: &egui::ColorImage) -> Result<(), String> {
    if let Some(dir) = std::path::Path::new(path).parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let [w, h] = image.size;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w as u32, h as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut writer = enc.write_header().map_err(|e| e.to_string())?;
    let data: Vec<u8> = image.pixels.iter().flat_map(|p| p.to_array()).collect();
    writer.write_image_data(&data).map_err(|e| e.to_string())
}

const W: f32 = 1320.0;
const H: f32 = 840.0;

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let shot = args.iter().position(|a| a == "--screenshot").and_then(|i| args.get(i + 1).cloned());

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Session Drummer")
        .with_app_id("session-drummer")
        .with_inner_size([W, H])
        .with_min_inner_size([1180.0, 760.0]);
    // Taskbar / title-bar icon on Windows and X11 (Wayland uses the .desktop file's Icon=).
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon/session-drummer-256.png")) {
        viewport = viewport.with_icon(icon);
    }
    if let Some(path) = shot.clone() {
        // Fallback: if the desktop never draws the window, paint the same UI in memory.
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(8));
            // the screenshot hooks (SESSION_DRUMMER_VIEW, _FIND, _LISTEN…) apply here too
            let mut app = App::new(Engine::new(false), Some(path.clone()));
            let image = softrender::render(W as usize, H as usize, |ctx| app.draw(ctx));
            match save_png(&path, &image) {
                Ok(_) => std::process::exit(0),
                Err(e) => {
                    eprintln!("screenshot failed: {e}");
                    std::process::exit(1);
                }
            }
        });
        viewport = viewport.with_active(false);
        #[cfg(target_os = "windows")]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }
    #[allow(unused_mut)]
    let mut options = eframe::NativeOptions { viewport, ..Default::default() };
    #[cfg(target_os = "macos")]
    if shot.is_some() {
        use winit::platform::macos::EventLoopBuilderExtMacOS;
        options.event_loop_builder = Some(Box::new(|b| {
            b.with_activate_ignoring_other_apps(false);
        }));
    }
    // `--play-along <song> <dir> [drummer] [follow|own] [bpm]`: the song with the drummer mixed in
    if let Some(i) = args.iter().position(|a| a == "--play-along") {
        let song = std::path::PathBuf::from(args.get(i + 1).cloned().unwrap_or_default());
        let dir = std::path::PathBuf::from(args.get(i + 2).cloned().unwrap_or_else(|| ".".into()));
        let drummer = args.get(i + 3).cloned();
        let follow = args.get(i + 4).is_some_and(|a| a == "follow");
        let tempo = args.get(i + 5).and_then(|t| t.parse::<f32>().ok());
        match demo::play_along(&song, &dir, drummer.as_deref(), follow, tempo) {
            Ok(notes) => print!("{notes}"),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        return Ok(());
    }
    // `--analyse <file> [bpm]`: what "Listen to a song" hears, as JSON
    if let Some(i) = args.iter().position(|a| a == "--analyse") {
        let path = std::path::PathBuf::from(args.get(i + 1).cloned().unwrap_or_default());
        let force = args.get(i + 2).and_then(|t| t.parse::<f32>().ok());
        let t0 = std::time::Instant::now();
        match listen::analyse(&path, force) {
            Ok(h) => println!("{}", serde_json::to_string_pretty(&listen::summary(&h, t0.elapsed().as_secs_f32())).unwrap()),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        return Ok(());
    }
    // `--describe "<request>"`: ask a brain about the default song and print
    // what it would change (SESSION_DRUMMER_BRAIN=builtin|local|claude)
    if let Some(i) = args.iter().position(|a| a == "--describe") {
        let text = args.get(i + 1).cloned().unwrap_or_default();
        let st = groove::STYLES.iter().find(|s| s.drummer == "Rhett").unwrap();
        let state = describe::State {
            drummer: st.drummer,
            tempo: st.tempo,
            era: "90s".into(),
            selected: 1,
            sections: ui::default_song(st).into_iter().map(|s| (s.name, s.bars, s.meter, s.perf)).collect(),
        };
        let mut set = describe::Settings::load();
        set.brain = match std::env::var("SESSION_DRUMMER_BRAIN").as_deref() {
            Ok("local") => describe::Brain::Local,
            Ok("claude") => describe::Brain::Claude,
            _ => describe::Brain::BuiltIn,
        };
        if let Ok(m) = std::env::var("SESSION_DRUMMER_MODEL") {
            set.ollama_model = m;
        }
        let t = std::time::Instant::now();
        let slot = describe::ask(&set, Default::default(), state, text, || {});
        loop {
            if let Some(r) = slot.lock().unwrap().take() {
                match r {
                    Ok(c) => println!("{c:#?}"),
                    Err(e) => eprintln!("error: {e}"),
                }
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        eprintln!("({:.1}s)", t.elapsed().as_secs_f32());
        return Ok(());
    }
    if let Some(i) = args.iter().position(|a| a == "--cymbals") {
        let out = args.get(i + 1).cloned().unwrap_or_else(|| "cymbals.wav".into());
        if let Err(e) = demo::cymbals(std::path::Path::new(&out)) {
            eprintln!("{e}");
        }
        return Ok(());
    }
    if let Some(i) = args.iter().position(|a| a == "--demo") {
        let dir = args.get(i + 1).cloned().unwrap_or_else(|| "demos".into());
        let only = args.get(i + 2).cloned().filter(|o| o != "all");
        let meter = Meter::ALL.into_iter().find(|m| args.get(i + 3).map(|a| a == m.label()).unwrap_or(false)).unwrap_or_default();
        if let Err(e) = demo::run(std::path::Path::new(&dir), only.as_deref(), meter) {
            eprintln!("demo failed: {e}");
            std::process::exit(1);
        }
        std::process::exit(0);
    }
    // session-drummer --import-drum-maps kit1.txt kit2.txt ...: automatic remapping in bulk
    if let Some(i) = args.iter().position(|a| a == "--import-drum-maps") {
        let files: Vec<std::path::PathBuf> = args[i + 1..].iter().map(Into::into).collect();
        let (maps, skipped, saved) = ui::add_kit_maps(&files);
        for m in &maps {
            let stand: Vec<&str> = m.stand_ins.iter().map(|p| p.label()).collect();
            println!("{}{}", m.name, if stand.is_empty() { String::new() } else { format!("  (stand-ins: {})", stand.join(", ")) });
        }
        for f in &skipped {
            println!("skipped {f}: no kick or snare in it");
        }
        if let Err(e) = saved {
            eprintln!("couldn't save: {e}");
            std::process::exit(1);
        }
        println!("{} drum maps saved", maps.len());
        return Ok(());
    }
    if args.iter().any(|a| a == "--selftest") {
        for st in STYLES {
            for p in st.kicks.iter().chain(st.snares.iter()).chain(st.hats.iter()) {
                assert_eq!(p.len(), 16, "{} pattern {p}", st.drummer);
            }
            assert!(GENRES.contains(&st.genre), "{} genre", st.drummer);
            let mut secs = default_song(st);
            for s in secs.iter_mut() { apply_preset(&mut s.perf, &st.presets[5]); s.perf.count_in = true; s.perf.ending = Ending::Stop; }
            let n = render_song(st, &secs).len();
            print!("{}:{} ", st.drummer, n);
        }
        println!("\n{} drummers, {} genres", STYLES.len(), GENRES.len());
        {
            let t0 = std::time::Instant::now();
            // SESSION_DRUMMER_KIT=<folder> tests any kit (DrumGizmo, Hydrogen, SFZ, plain files)
            let kit_dir = std::env::var_os("SESSION_DRUMMER_KIT").map(std::path::PathBuf::from).or_else(samples::find_default);
            match kit_dir.map(|f| samples::load(&f)).unwrap_or_else(samples::load_builtin) {
                Ok(k) => {
                    println!("samples: {} drums={} files={} in {:.1}s", k.name, k.drums, k.files, t0.elapsed().as_secs_f32());
                    let k = Arc::new(k);
                    for p in Piece::ALL {
                        let layers: Vec<String> = k.pieces[p.idx()].iter().map(|l| format!("{:.2}x{}", l.level, l.takes.len())).collect();
                        let mut kit = synth::Kit::new();
                        kit.samples = Some(k.clone());
                        kit.trigger(p, 100, 0, 3);
                        let mut peak = 0f32;
                        for _ in 0..24000 { let (l, r) = kit.next(48000.0, 3); peak = peak.max(l.abs()).max(r.abs()); }
                        println!("  {:<11} peak={:.2} layers={:?}", p.label(), peak, layers);
                    }
                }
                Err(e) => println!("samples error: {e}"),
            }
        }
        {
            let hat = samples::builtin_closed_hat();
            println!("built-in closed hat: {:?}", hat.iter().map(|l| (l.level, l.takes.len(), l.takes.first().map(|t| t.frames))).collect::<Vec<_>>());
            for mode in 0..3u8 {
                let mut kit = synth::Kit::new();
                kit.hat_mode = mode;
                kit.hat_layers = if mode == samples::HAT_BUILTIN { Some(hat.clone()) } else { None };
                kit.trigger(Piece::HatClosed, 100, 0, 3);
                let mut peak = 0f32;
                for _ in 0..12000 { let (l, r) = kit.next(48000.0, 3); peak = peak.max(l.abs()).max(r.abs()); }
                println!("  hat mode {} ({}) peak={:.2}", mode, samples::HAT_SOURCES[mode as usize], peak);
            }
        }
        for (ei, e) in synth::ERAS.iter().enumerate() {
            let mut kit = synth::Kit::new();
            let (mut peak, mut sum, mut bad) = (0f32, 0f64, false);
            for i in 0..96000 {
                if i % 12000 == 0 && i < 48000 {
                    kit.trigger(Piece::Kick, 110, 0, ei);
                    kit.trigger(Piece::HatClosed, 90, 0, ei);
                }
                if i % 24000 == 12000 && i < 48000 {
                    kit.trigger(Piece::Snare, 115, 0, ei);
                    kit.trigger(Piece::TomFloor, 90, 0, ei);
                }
                let (l, r) = kit.next(48000.0, ei);
                bad |= !l.is_finite() || !r.is_finite();
                peak = peak.max(l.abs()).max(r.abs());
                sum += (l * l) as f64; if i == 95999 { println!("  tail l={l:.3}"); }
            }
            println!("era {} peak={:.2} rms={:.3} finite={}", e.name, peak, (sum / 96000.0).sqrt(), !bad);
        }
        let app = App::new(Engine::new(true), None);
        {
            let mut sh = app.engine.shared.lock().unwrap();
            sh.playing = true;
            sh.sound_on = true;
        }
        std::thread::sleep(Duration::from_secs(3));
        let sh = app.engine.shared.lock().unwrap();
        let hits = sh.last_hit.iter().filter(|t| **t > 0.0).count();
        println!("audio_ok={} events={} pos={:.0} clock={:.2} pieces_hit={} level={:.3}", sh.audio_ok, app.events.len(), sh.pos, sh.clock, hits, sh.level);
        println!("{}", app.engine.midi_status.lock().unwrap());
        let bytes = midifile::write(&app.events, (0, song_ticks(&app.sections)), app.tempo, "test", &meter_changes(&app.sections, (0, song_ticks(&app.sections))), &groove::gm_map(), &[]);
        std::fs::write("shots/selftest.mid", &bytes).ok();
        println!("midi bytes={}", bytes.len());
        std::process::exit(0);
    }
    let audio = shot.is_none();
    eframe::run_native(
        "Session Drummer",
        options,
        Box::new(move |cc| {
            style(&cc.egui_ctx);
            Ok(Box::new(Window::new(App::new(Engine::new(audio), shot))))
        }),
    )
}
