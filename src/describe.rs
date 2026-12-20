//! "Describe the sound": type what you want ("a laid-back 70s chorus with
//! more ghost notes") and the drummer's controls change to match.
//!
//! Three brains, all producing the same `Changes`:
//! - Built-in: offline keyword matching, no setup.
//! - Local: a model running in Ollama on this computer (nothing leaves it).
//! - Claude: Anthropic's API, with the reply constrained to the controls'
//!   JSON schema (structured outputs).
//!
//! Only the controls change; the patterns are still the drummer's own.

use crate::groove::{Meter, PercKind, Perf, TimeFeel, STYLES};

#[path = "influences.rs"]
pub mod influences;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const CLAUDE_MODEL: &str = "claude-opus-5-5";
const ANTHROPIC_VERSION: &str = "2026-10-21";
const OLLAMA_URL: &str = "http://localhost:11434";
/// Long conversations start over rather than trimming old turns (the API
/// expects history to be replayed unchanged).
const MAX_TURNS: usize = 24;

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Brain {
    BuiltIn,
    Local,
    Claude,
}

impl Brain {
    pub fn label(self) -> &'static str {
        match self {
            Brain::BuiltIn => "Built-in",
            Brain::Local => "Local AI (Ollama)",
            Brain::Claude => "Claude",
        }
    }
    pub fn hint(self) -> &'static str {
        match self {
            Brain::BuiltIn => "Understands common words (louder, busier, laid back, open hats, 7/8, 70s, a drummer's name). Works offline with no setup.",
            Brain::Local => "A language model running in Ollama on this computer. Understands looser descriptions; nothing leaves your machine.",
            Brain::Claude => "Anthropic's Claude. Understands the most, including references to styles and eras. Needs an API key or `ant auth login`, and each request is billed to your Anthropic account.",
        }
    }
}

/// Settings kept between runs (never the API key, which lives in its own file).
#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Settings {
    pub brain: Brain,
    pub ollama_url: String,
    pub ollama_model: String,
    pub claude_model: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { brain: Brain::BuiltIn, ollama_url: OLLAMA_URL.into(), ollama_model: String::new(), claude_model: CLAUDE_MODEL.into() }
    }
}

fn config_dir() -> Option<PathBuf> {
    let home = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")).ok()?;
    Some(PathBuf::from(home).join(".config").join("session-drummer"))
}

impl Settings {
    pub fn load() -> Settings {
        config_dir()
            .and_then(|d| std::fs::read_to_string(d.join("describe.json")).ok())
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }
    pub fn store(&self) {
        if let Some(d) = config_dir() {
            let _ = std::fs::create_dir_all(&d);
            if let Ok(s) = serde_json::to_string_pretty(self) {
                let _ = std::fs::write(d.join("describe.json"), s);
            }
        }
    }
}

/// The saved key, if the person typed one in (kept out of songs and DAW projects).
pub fn saved_key() -> Option<String> {
    let k = std::fs::read_to_string(config_dir()?.join("anthropic-key")).ok()?;
    let k = k.trim().to_string();
    (!k.is_empty()).then_some(k)
}

pub fn store_key(key: &str) -> Result<(), String> {
    let d = config_dir().ok_or("no home folder")?;
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    let f = d.join("anthropic-key");
    if key.trim().is_empty() {
        let _ = std::fs::remove_file(&f);
        return Ok(());
    }
    std::fs::write(&f, key.trim()).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

enum Auth {
    Key(String),
    Bearer(String),
}

/// An API key from the environment or the saved file, else the `ant` CLI's
/// sign-in (`ant auth login`).
fn claude_auth() -> Result<Auth, String> {
    if let Ok(k) = std::env::var("ANTHROPIC_API_KEY")
        && !k.trim().is_empty() {
            return Ok(Auth::Key(k.trim().into()));
        }
    if let Some(k) = saved_key() {
        return Ok(Auth::Key(k));
    }
    if let Ok(out) = std::process::Command::new("ant").args(["auth", "print-credentials", "--access-token"]).output()
        && out.status.success() {
            let t = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !t.is_empty() {
                return Ok(Auth::Bearer(t));
            }
        }
    Err("Claude needs credentials: paste an API key below, or sign in with `ant auth login` in a terminal.".into())
}

pub fn claude_ready() -> bool {
    std::env::var("ANTHROPIC_API_KEY").map(|k| !k.trim().is_empty()).unwrap_or(false) || saved_key().is_some()
}

/// What the brain wants changed. Everything is optional: only what the
/// person asked about is set.
#[derive(Default, Debug, Clone, PartialEq, serde::Deserialize)]
#[serde(default)]
pub struct Changes {
    #[serde(deserialize_with = "or_default")]
    pub reply: String,
    pub drummer: Option<String>,
    pub tempo: Option<f32>,
    pub era: Option<String>,
    #[serde(deserialize_with = "or_default")]
    pub sections: Vec<String>,
    pub meter: Option<String>,
    pub preset: Option<String>,
    pub complexity: Option<f32>,
    pub loudness: Option<f32>,
    pub fills: Option<f32>,
    pub swing: Option<f32>,
    pub ghost_notes: Option<f32>,
    pub push_pull: Option<f32>,
    pub hat_open: Option<f32>,
    pub humanize: Option<f32>,
    pub bar_variation: Option<f32>,
    pub dynamics: Option<f32>,
    pub feel: Option<String>,
    pub kick_snare: Option<i32>,
    pub hihat: Option<i32>,
    pub cymbals: Option<i32>,
    pub toms: Option<i32>,
    pub percussion: Option<i32>,
    pub percussion_sound: Option<String>,
    pub crash_on_entry: Option<bool>,
    pub count_in: Option<bool>,
    pub ending: Option<String>,
    /// Relative moves ("loudness: much more"), applied to each section from
    /// where it is now. What small local models answer with.
    #[serde(deserialize_with = "or_default")]
    pub moves: Vec<Move>,
}

#[derive(Default, Debug, Clone, PartialEq, serde::Deserialize)]
#[serde(default)]
pub struct Move {
    pub control: String,
    pub direction: String,
}

/// Controls a move can name, and the directions.
pub const MOVE_CONTROLS: [&str; 15] = [
    "complexity", "loudness", "fills", "swing", "ghost_notes", "laid_back", "open_hats", "looseness", "bar_variation", "dynamics",
    "kick_snare", "hihat", "cymbals", "toms", "percussion",
];
pub const MOVE_DIRECTIONS: [&str; 6] = ["much less", "less", "more", "much more", "off", "on"];

/// Apply relative moves to one section's settings.
pub fn apply_moves(perf: &mut Perf, moves: &[Move]) {
    for m in moves {
        let d = m.direction.trim().to_lowercase();
        let step: f32 = match d.as_str() {
            "much less" => -0.35,
            "less" => -0.18,
            "more" => 0.18,
            "much more" => 0.35,
            _ => 0.0,
        };
        let unit = |v: &mut f32| *v = (*v + step).clamp(0.0, 1.0);
        let part = |p: &mut crate::groove::Part| match d.as_str() {
            "off" => p.on = false,
            "on" => p.on = true,
            _ => {
                let n = if step.abs() > 0.3 { 2 } else { 1 };
                if step > 0.0 {
                    if p.on { p.var = (p.var + n).min(4) } else { p.on = true }
                } else if step < 0.0 {
                    if p.var == 0 || (p.var as i32) < n as i32 { p.on = false } else { p.var -= n }
                }
            }
        };
        match m.control.trim() {
            "complexity" => unit(&mut perf.complexity),
            "loudness" => unit(&mut perf.loudness),
            "fills" => unit(&mut perf.fills),
            "swing" => unit(&mut perf.swing),
            "ghost_notes" => unit(&mut perf.ghost),
            "hat_open" | "open_hats" => unit(&mut perf.hat_open),
            "humanize" | "looseness" => unit(&mut perf.humanize),
            "laid_back" => perf.push = (perf.push - step * 2.0).clamp(-1.0, 1.0),
            "bar_variation" => unit(&mut perf.variation),
            "dynamics" => unit(&mut perf.dynamics),
            "push_pull" => perf.push = (perf.push + step * 2.0).clamp(-1.0, 1.0),
            "kick_snare" => part(&mut perf.kick_snare),
            "hihat" => part(&mut perf.hihat),
            "cymbals" => part(&mut perf.cymbals),
            "toms" => part(&mut perf.toms),
            "percussion" => part(&mut perf.perc),
            _ => {}
        }
    }
}

/// Small models sometimes send `null` instead of leaving a field out.
fn or_default<'de, D: serde::Deserializer<'de>, T: Default + serde::Deserialize<'de>>(d: D) -> Result<T, D::Error> {
    Ok(<Option<T> as serde::Deserialize>::deserialize(d)?.unwrap_or_default())
}

/// Where things stand now, so "more" and "less" mean something.
pub struct State {
    pub drummer: &'static str,
    pub tempo: f32,
    pub era: String,
    pub selected: usize,
    pub sections: Vec<(String, u32, Meter, Perf)>,
}

fn part(p: &crate::groove::Part) -> i32 {
    if p.on { p.var as i32 } else { -1 }
}

fn feel_name(f: TimeFeel) -> &'static str {
    match f {
        TimeFeel::Half => "half",
        TimeFeel::Normal => "normal",
        TimeFeel::Double => "double",
        TimeFeel::Auto => "auto",
    }
}

fn r2(x: f32) -> f64 {
    (x as f64 * 100.0).round() / 100.0
}

pub fn state_json(s: &State) -> Value {
    let secs: Vec<Value> = s
        .sections
        .iter()
        .enumerate()
        .map(|(i, (name, bars, meter, p))| {
            json!({
                "name": name, "bars": bars, "selected": i == s.selected, "meter": meter.label(),
                "complexity": r2(p.complexity), "loudness": r2(p.loudness), "fills": r2(p.fills), "swing": r2(p.swing),
                "ghost_notes": r2(p.ghost), "push_pull": r2(p.push), "hat_open": r2(p.hat_open), "humanize": r2(p.humanize),
                "bar_variation": r2(p.variation), "dynamics": r2(p.dynamics), "feel": feel_name(p.feel),
                "kick_snare": part(&p.kick_snare), "hihat": part(&p.hihat), "cymbals": part(&p.cymbals), "toms": part(&p.toms),
                "percussion": part(&p.perc), "percussion_sound": p.perc_kind.label(),
                "crash_on_entry": p.crash_entry, "count_in": p.count_in,
                "ending": match p.ending { crate::groove::Ending::Fill => "fill", crate::groove::Ending::Stop => "stop" },
            })
        })
        .collect();
    json!({ "drummer": s.drummer, "tempo": s.tempo.round(), "sound_era": s.era, "sections": secs })
}

/// The controls as a JSON schema: what the model is allowed to answer with.
/// Every control is required but may be null ("leave it alone"), so even a
/// small local model has to consider each one; the reply comes last, after
/// the decisions it explains.
pub fn schema() -> Value {
    let or_null = |v: Value| json!({ "anyOf": [v, { "type": "null" }] });
    let num = |d: &str| or_null(json!({ "type": "number", "description": d }));
    let part = |d: &str| or_null(json!({ "type": "integer", "description": format!("{d} -1 turns it off; 0 (simplest) to 4 (busiest) picks its pattern.") }));
    let pick = |vals: Vec<&str>, d: &str| or_null(json!({ "type": "string", "enum": vals, "description": d }));
    let flag = |d: &str| or_null(json!({ "type": "boolean", "description": d }));
    let drummers: Vec<&str> = STYLES.iter().map(|s| s.drummer).collect();
    let meters: Vec<&str> = Meter::ALL.iter().map(|m| m.label()).collect();
    let eras: Vec<&str> = crate::synth::ERAS.iter().map(|e| e.name).collect();
    let percs: Vec<&str> = PercKind::ALL.iter().map(|p| p.label()).collect();
    let props: Vec<(&str, Value)> = vec![
        ("sections", json!({ "type": "array", "items": { "type": "string" }, "description": "Section names to change (every section with that name), or [\"all\"]. Empty means the selected section." })),
        ("drummer", pick(drummers, "Switch drummer (whole song), only when a different player suits the request better.")),
        ("tempo", or_null(json!({ "type": "number", "description": "Song tempo in BPM, 40 to 240." }))),
        ("era", pick(eras, "Recording era of the built-in kit's sound (whole song).")),
        ("meter", pick(meters, "Time signature.")),
        ("preset", or_null(json!({ "type": "string", "description": "Name of one of the current drummer's presets; applied before the other values." }))),
        ("complexity", num("0 simple to 1 complex: how busy the groove is.")),
        ("loudness", num("0 soft to 1 loud: how hard the drummer plays.")),
        ("fills", num("0 to 1: how often and how big the fills are.")),
        ("swing", num("0 straight to 1 full triplet swing.")),
        ("ghost_notes", num("0 few to 1 many quiet snare ghost notes.")),
        ("push_pull", num("-1 laid back (behind the beat) to 1 pushed (ahead of it).")),
        ("hat_open", num("0 tight closed hi-hat to 1 washy open hi-hat.")),
        ("humanize", num("0 tight and machine-like to 1 loose and human.")),
        ("bar_variation", num("0 the same every bar to 1 restless, always changing.")),
        ("dynamics", num("0 even velocities to 1 wild accents.")),
        ("feel", pick(vec!["half", "normal", "double", "auto"], "Half-time, normal or double-time feel, or auto (picked from the tempo).")),
        ("kick_snare", part("Kick and snare.")),
        ("hihat", part("Hi-hat.")),
        ("cymbals", part("Ride and crash cymbals.")),
        ("toms", part("Toms (3 and 4 are tom grooves).")),
        ("percussion", part("Extra percussion.")),
        ("percussion_sound", pick(percs, "Which percussion instrument plays.")),
        ("crash_on_entry", flag("Crash on the first beat of the section.")),
        ("count_in", flag("Sticks count in before the section.")),
        ("ending", pick(vec!["fill", "stop"], "End the section with a fill into the next, or a hard stop.")),
        ("reply", json!({ "type": "string", "description": "One or two short sentences to the musician saying what you changed and why it gets the sound they described, or why you changed nothing." })),
    ];
    let required: Vec<&str> = props.iter().map(|(k, _)| *k).collect();
    let mut map = serde_json::Map::new();
    for (k, v) in props {
        map.insert(k.to_string(), v);
    }
    json!({ "type": "object", "additionalProperties": false, "required": required, "properties": map })
}

/// The small job for local models: name only what moves, and which way.
/// A short answer is a fast answer on a CPU.
pub fn local_schema() -> Value {
    let or_null = |v: Value| json!({ "anyOf": [v, { "type": "null" }] });
    let drummers: Vec<&str> = STYLES.iter().map(|s| s.drummer).collect();
    let meters: Vec<&str> = Meter::ALL.iter().map(|m| m.label()).collect();
    let eras: Vec<&str> = crate::synth::ERAS.iter().map(|e| e.name).collect();
    let percs: Vec<&str> = PercKind::ALL.iter().map(|p| p.label()).collect();
    json!({
        "type": "object",
        "additionalProperties": false,
        // only these two are required: a short answer is a fast answer
        "required": ["moves", "reply"],
        "properties": {
            "moves": { "type": "array", "items": {
                "type": "object", "additionalProperties": false, "required": ["control", "direction"],
                "properties": { "control": { "type": "string", "enum": MOVE_CONTROLS }, "direction": { "type": "string", "enum": MOVE_DIRECTIONS } } } },
            "feel": or_null(json!({ "type": "string", "enum": ["half", "normal", "double", "auto"] })),
            "percussion_sound": or_null(json!({ "type": "string", "enum": percs })),
            "drummer": or_null(json!({ "type": "string", "enum": drummers })),
            "tempo": or_null(json!({ "type": "number" })),
            "meter": or_null(json!({ "type": "string", "enum": meters })),
            "era": or_null(json!({ "type": "string", "enum": eras })),
            "reply": { "type": "string" }
        }
    })
}

pub fn local_prompt(state: &State) -> String {
    let mut s = String::from(
        "You steer a virtual drummer. The musician describes the drums they want; answer with the smallest set of control moves that gets there.\n\
         Controls (move each with much less / less / more / much more):\n\
         complexity = how busy the groove is; loudness = how hard he hits; fills = how many and how big; swing = shuffle (less = straighter); \
         ghost_notes = quiet snare notes; laid_back = sitting behind the beat (less = pushing ahead, urgent); \
         open_hats = washy open hi-hat (less = tight closed hats); looseness = human and sloppy (less = tighter, machine-like); \
         bar_variation = restless (less = the same every bar); dynamics = wild accents (less = even).\n\
         Parts (kick_snare, hihat, cymbals, toms, percussion): more = busier pattern, less = simpler, off / on.\n\
         Also, only if asked: feel (half / normal / double time, or auto), percussion_sound, tempo in bpm, meter, era (recording sound), drummer.\n\
         Rules: only move what the request is about or clearly implies (\"heavier\" = louder, more open hats, bigger fills). \
         Everything else stays as it is: leave it out. Leave out feel, percussion_sound, drummer, tempo, meter and era unless asked. \
         Change drummer only if the musician names one, or a genre the current drummer doesn't play. \
         If the request isn't about the drums, give no moves and say so. reply: under 12 words.\n\
         Drummers by genre: ",
    );
    let mut genres: Vec<String> = Vec::new();
    for g in crate::groove::GENRES {
        let names: Vec<&str> = STYLES.iter().filter(|st| st.genre == g).map(|st| st.drummer).collect();
        genres.push(format!("{g}: {}", names.join(", ")));
    }
    s.push_str(&genres.join("; "));
    let st = STYLES.iter().find(|x| x.drummer == state.drummer).unwrap_or(&STYLES[0]);
    s.push_str(&format!("\nThe current drummer is {} ({}, {}).", st.drummer, st.genre, st.tag));
    s
}

fn local_turn(state: &State, text: &str) -> String {
    let sel = &state.sections[state.selected.min(state.sections.len().saturating_sub(1))];
    let p = &sel.3;
    let part = |x: &crate::groove::Part| if x.on { format!("{}/4", x.var) } else { "off".into() };
    format!(
        "Now ({} section): loudness {:.2}, complexity {:.2}, fills {:.2}, swing {:.2}, ghost_notes {:.2}, push_pull {:.2}, hat_open {:.2}, humanize {:.2}; \
         hihat {}, cymbals {}, toms {}, percussion {}; feel {}; tempo {:.0}; meter {}; era {}.\nRequest: {}",
        sel.0, p.loudness, p.complexity, p.fills, p.swing, p.ghost, p.push, p.hat_open, p.humanize,
        part(&p.hihat), part(&p.cymbals), part(&p.toms), part(&p.perc), feel_name(p.feel), state.tempo, sel.2.label(), state.era, text
    )
}

/// Everything that doesn't change from request to request: the controls and
/// the roster (kept first and identical so it can be cached).
pub fn system_prompt() -> String {
    let mut s = String::from(
        "You are the session drummer's ears inside Session Drummer, a virtual-drummer app. A musician describes the drum sound or feel they want, in their own words; you answer with control settings that get it.\n\n\
         How the controls work:\n\
         - Each song section (Intro, Verse, Chorus...) has its own performance settings. Change the sections the musician names; if they name none, change only the selected one. Say \"all\" for the whole song.\n\
         - Numbers run 0 to 1 (push_pull -1 to 1). Part settings (kick_snare, hihat, cymbals, toms, percussion) are -1 for off or 0 to 4 for the pattern, simple to busy.\n\
         - The drummer, tempo and sound era are for the whole song. Switch drummer only when the request clearly needs a different player, style or genre.\n\
         - Each drummer plays their own original patterns; you can't write notes, only steer the drummer.\n\n\
         Rules:\n\
         - Set only the fields the request is about, plus ones it plainly implies (\"heavier\" can mean louder, more open hats and bigger fills). Every other field is null. Put the actual values in the fields; the reply only explains them.\n\
         - Words like \"more\" and \"less\" are relative to the current settings, which come with each request. Move values by about 0.15 to 0.3 for \"a bit\", more for \"a lot\".\n\
         - If a request names a famous musician or band, emulate the style and era they're known for (feel, dynamics, fills, where they sit against the beat) with the closest drummer, and say whose style it is. You steer the controls; the patterns stay the drummer's own, so don't claim to play their actual parts.\n\
         - If the request has nothing to do with the drums, or can't be done with these controls, change nothing and say so in the reply.\n\
         - The reply is shown in the app: one or two plain sentences, no lists.\n\n\
         Drummers (name - genre - style - tempo they suit - presets):\n",
    );
    for st in STYLES {
        let presets: Vec<&str> = st.presets.iter().map(|p| p.name).collect();
        s.push_str(&format!("- {} - {} - {}: {} - {:.0} bpm - presets: {}\n", st.drummer, st.genre, st.tag, st.blurb, st.tempo, presets.join(", ")));
    }
    s.push_str("\nStyle references (when a request names one of these, start from this drummer, era and feel; for anyone else, pick the closest drummer and era yourself):\n");
    for inf in influences::INFLUENCES {
        s.push_str(&format!("- {}: {} -> {}, {}\n", inf.who, inf.sound, inf.drummer, inf.era));
    }
    s.push_str("\nSound eras:\n");
    for e in crate::synth::ERAS.iter() {
        s.push_str(&format!("- {}: {}\n", e.name, e.blurb));
    }
    s.push_str("\nTime signatures:\n");
    for m in Meter::ALL {
        s.push_str(&format!("- {}: {}\n", m.label(), m.hint()));
    }
    s
}

fn user_turn(state: &State, text: &str) -> String {
    format!("Current settings:\n{}\n\nRequest: {}", state_json(state), text)
}

/// One conversation with one brain.
#[derive(Default)]
pub struct Conversation {
    claude: Vec<Value>,
    local: Vec<Value>,
}

impl Conversation {
    pub fn clear(&mut self) {
        self.claude.clear();
        self.local.clear();
    }
}

pub type Pending = Arc<Mutex<Option<Result<Changes, String>>>>;

/// Ask in the background; the answer lands in the returned slot.
pub fn ask(settings: &Settings, conv: Arc<Mutex<Conversation>>, state: State, text: String, wake: impl Fn() + Send + 'static) -> Pending {
    let slot: Pending = Arc::new(Mutex::new(None));
    let out = slot.clone();
    let settings = settings.clone();
    std::thread::spawn(move || {
        let r = match settings.brain {
            Brain::BuiltIn => Ok(builtin(&state, &text)),
            Brain::Local => ask_ollama(&settings, &mut conv.lock().unwrap(), &state, &text),
            Brain::Claude => ask_claude(&settings, &mut conv.lock().unwrap(), &state, &text),
        };
        *out.lock().unwrap() = Some(r);
        wake();
    });
    slot
}

fn agent(secs: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(secs)))
        .http_status_as_error(false)
        .build()
        .into()
}

fn parse_changes(text: &str) -> Result<Changes, String> {
    // some local models wrap the JSON in prose or a code fence
    let t = text.trim();
    let (a, b) = (t.find('{'), t.rfind('}'));
    let body = match (a, b) {
        (Some(a), Some(b)) if b > a => &t[a..=b],
        _ => t,
    };
    serde_json::from_str(body).map_err(|e| format!("The answer wasn't in the expected form ({e})."))
}

fn ask_claude(settings: &Settings, conv: &mut Conversation, state: &State, text: &str) -> Result<Changes, String> {
    let auth = claude_auth()?;
    if conv.claude.len() >= MAX_TURNS * 2 {
        conv.claude.clear();
    }
    let mut messages = conv.claude.clone();
    messages.push(json!({ "role": "user", "content": user_turn(state, text) }));
    let model = if settings.claude_model.trim().is_empty() { CLAUDE_MODEL } else { settings.claude_model.trim() };
    let body = json!({
        "model": model,
        "max_tokens": 16000,
        "system": [{ "type": "text", "text": system_prompt(), "cache_control": { "type": "ephemeral" } }],
        // a quick musical judgement, not a research task: keep it snappy
        "output_config": { "effort": "low", "format": { "type": "json_schema", "schema": schema() } },
        // if a safety classifier declines, let the API retry on a fallback model
        "fallbacks": "default",
        "messages": messages,
    });
    let mut req = agent(180)
        .post("https://api.anthropic.com/v1/messages")
        .header("content-type", "application/json")
        .header("anthropic-version", ANTHROPIC_VERSION)
        .header("anthropic-beta", "server-side-fallback-2026-07-01");
    req = match &auth {
        Auth::Key(k) => req.header("x-api-key", k),
        Auth::Bearer(t) => req.header("authorization", &format!("Bearer {t}")),
    };
    let mut resp = req.send(body.to_string()).map_err(|e| format!("Couldn't reach Claude: {e}"))?;
    let status = resp.status().as_u16();
    let raw = resp.body_mut().read_to_string().map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_str(&raw).map_err(|_| format!("Claude answered with HTTP {status}"))?;
    if let Some(err) = v.get("error") {
        let msg = err.get("message").and_then(Value::as_str).unwrap_or("unknown error");
        return Err(match status {
            401 => "Claude rejected the credentials (HTTP 401). Check the API key, or sign in again with `ant auth login`.".into(),
            429 => format!("Claude is rate-limiting requests right now: {msg}"),
            _ => format!("Claude error (HTTP {status}): {msg}"),
        });
    }
    match v.get("stop_reason").and_then(Value::as_str) {
        Some("refusal") => return Err("Claude declined this request.".into()),
        Some("max_tokens") => return Err("Claude's answer was cut off; try a shorter request.".into()),
        _ => {}
    }
    let content = v.get("content").cloned().unwrap_or(Value::Array(vec![]));
    let text_out: String = content
        .as_array()
        .map(|a| a.iter().filter(|b| b["type"] == "text").filter_map(|b| b["text"].as_str()).collect())
        .unwrap_or_default();
    let changes = parse_changes(&text_out)?;
    // keep the whole answer (thinking included) so the next turn replays it unchanged
    conv.claude = messages;
    conv.claude.push(json!({ "role": "assistant", "content": content }));
    Ok(changes)
}

/// The models installed in Ollama, for the picker.
pub fn ollama_models(url: &str) -> Result<Vec<String>, String> {
    let mut resp = agent(4).get(&format!("{}/api/tags", url.trim_end_matches('/'))).call().map_err(|_| "Ollama isn't running".to_string())?;
    let v: Value = serde_json::from_str(&resp.body_mut().read_to_string().map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    Ok(v["models"].as_array().map(|a| a.iter().filter_map(|m| m["name"].as_str().map(String::from)).collect()).unwrap_or_default())
}

fn ask_ollama(settings: &Settings, _conv: &mut Conversation, state: &State, text: &str) -> Result<Changes, String> {
    // a famous name is answered from the style table: instant, and a small
    // model's memory of who played how isn't reliable
    if influences::find(text).is_some() {
        return Ok(builtin(state, text));
    }
    let url = if settings.ollama_url.trim().is_empty() { OLLAMA_URL } else { settings.ollama_url.trim() };
    let model = if settings.ollama_model.trim().is_empty() {
        ollama_models(url)?.into_iter().next().ok_or("Ollama has no models installed. Try `ollama pull qwen3:8b`.")?
    } else {
        settings.ollama_model.trim().to_string()
    };
    // each request stands alone: the current settings carry what "more" means,
    // and a short prompt is what makes a CPU-only model quick
    let body = json!({
        "model": model,
        "messages": [
            { "role": "system", "content": local_prompt(state) },
            { "role": "user", "content": local_turn(state, text) },
        ],
        "stream": false,
        "format": local_schema(),
        "think": false,
        "keep_alive": "30m",
        "options": { "temperature": 0.1, "num_predict": 200 },
    });
    let mut resp = agent(300)
        .post(&format!("{}/api/chat", url.trim_end_matches('/')))
        .header("content-type", "application/json")
        .send(body.to_string())
        .map_err(|_| format!("Couldn't reach Ollama at {url}. Is it running?"))?;
    let status = resp.status().as_u16();
    let raw = resp.body_mut().read_to_string().map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_str(&raw).map_err(|_| format!("Ollama answered with HTTP {status}"))?;
    if let Some(e) = v.get("error").and_then(Value::as_str) {
        return Err(format!("Ollama: {e}"));
    }
    let content = v["message"]["content"].as_str().unwrap_or("").to_string();
    let mut changes = parse_changes(&content)?;
    // what the words say outright beats the model's guess: sections, bpm,
    // time signature, era, a named drummer, and any control the keywords are
    // sure about ("urgent", "tighter", "quieter"), which small models can
    // get backwards
    let plain = builtin(state, text);
    let sure: [(&str, &str, Option<f32>); 10] = [
        ("complexity", "", plain.complexity),
        ("loudness", "", plain.loudness),
        ("fills", "", plain.fills),
        ("swing", "", plain.swing),
        ("ghost_notes", "", plain.ghost_notes),
        ("laid_back", "push_pull", plain.push_pull),
        ("open_hats", "hat_open", plain.hat_open),
        ("looseness", "humanize", plain.humanize),
        ("bar_variation", "", plain.bar_variation),
        ("dynamics", "", plain.dynamics),
    ];
    for (control, alias, v) in sure {
        if v.is_some() {
            changes.moves.retain(|m| m.control != control && (alias.is_empty() || m.control != alias));
        }
    }
    changes.complexity = plain.complexity.or(changes.complexity);
    changes.loudness = plain.loudness.or(changes.loudness);
    changes.fills = plain.fills.or(changes.fills);
    changes.swing = plain.swing.or(changes.swing);
    changes.ghost_notes = plain.ghost_notes.or(changes.ghost_notes);
    changes.push_pull = plain.push_pull.or(changes.push_pull);
    changes.hat_open = plain.hat_open.or(changes.hat_open);
    changes.humanize = plain.humanize.or(changes.humanize);
    changes.bar_variation = plain.bar_variation.or(changes.bar_variation);
    changes.dynamics = plain.dynamics.or(changes.dynamics);
    changes.sections = plain.sections;
    if plain.tempo.is_some() {
        changes.tempo = plain.tempo;
    }
    if plain.meter.is_some() {
        changes.meter = plain.meter;
    }
    if plain.era.is_some() {
        changes.era = plain.era;
    }
    if plain.drummer.is_some() {
        changes.drummer = plain.drummer;
    }
    // a small model's "same as now" isn't a change
    if changes.tempo.is_some_and(|t| (t - state.tempo).abs() < 1.0) {
        changes.tempo = None;
    }
    if changes.drummer.as_deref() == Some(state.drummer) {
        changes.drummer = None;
    }
    Ok(changes)
}

/// Load the model and read the instructions once, so the first real request
/// doesn't pay for either (on a CPU that's most of a minute).
pub fn warm_up(settings: &Settings, state: &State) {
    let url = if settings.ollama_url.trim().is_empty() { OLLAMA_URL.to_string() } else { settings.ollama_url.trim().to_string() };
    let model = settings.ollama_model.trim().to_string();
    if model.is_empty() {
        return;
    }
    let body = json!({
        "model": model,
        "messages": [{ "role": "system", "content": local_prompt(state) }, { "role": "user", "content": "Ready?" }],
        "stream": false,
        "think": false,
        "keep_alive": "30m",
        "options": { "num_predict": 1 },
    });
    std::thread::spawn(move || {
        let _ = agent(600).post(&format!("{}/api/chat", url.trim_end_matches('/'))).header("content-type", "application/json").send(body.to_string());
    });
}

// ---------- built-in: offline keyword matching ----------

fn has(t: &str, words: &[&str]) -> bool {
    words.iter().any(|w| {
        t.match_indices(w).any(|(i, _)| {
            let before = t[..i].chars().next_back().is_none_or(|c| !c.is_alphanumeric());
            let after = t[i + w.len()..].chars().next().is_none_or(|c| !c.is_alphanumeric());
            before && after
        })
    })
}

/// Fill in a style reference's feel wherever the request didn't say otherwise.
pub fn apply_influence(c: &mut Changes, inf: &influences::Influence, current: &str) {
    if c.drummer.is_none() && inf.drummer != current {
        c.drummer = Some(inf.drummer.into());
    }
    c.era.get_or_insert_with(|| inf.era.into());
    let [cx, ld, fl, sw, gh, pu, ho, hu] = inf.v;
    c.complexity.get_or_insert(cx);
    c.loudness.get_or_insert(ld);
    c.fills.get_or_insert(fl);
    c.swing.get_or_insert(sw);
    c.ghost_notes.get_or_insert(gh);
    c.push_pull.get_or_insert(pu);
    c.hat_open.get_or_insert(ho);
    c.humanize.get_or_insert(hu);
    if inf.toms != influences::KEEP && c.toms.is_none() {
        c.toms = Some(inf.toms as i32);
    }
    if let Some(f) = inf.feel {
        c.feel.get_or_insert_with(|| f.into());
    }
}

/// Common words to control moves, relative to the current settings.
pub fn builtin(state: &State, text: &str) -> Changes {
    let t = text.to_lowercase();
    let mut c = Changes::default();
    let mut did: Vec<String> = Vec::new();
    let mut cur = state.sections.get(state.selected).map(|s| s.3.clone()).unwrap_or_else(|| Perf::for_style(&STYLES[0]));
    // "like Copeland but softer" is softer than Copeland, not than now
    if let Some(inf) = influences::find(&t) {
        let [cx, ld, fl, sw, gh, pu, ho, hu] = inf.v;
        (cur.complexity, cur.loudness, cur.fills, cur.swing, cur.ghost, cur.push, cur.hat_open, cur.humanize) = (cx, ld, fl, sw, gh, pu, ho, hu);
    }
    let amt = if has(&t, &["a lot", "way", "much", "really", "very", "super", "huge", "massive"]) {
        0.35
    } else if has(&t, &["a bit", "slightly", "a little", "a touch", "little"]) {
        0.12
    } else {
        0.22
    };
    let up = |v: f32| (v + amt).clamp(0.0, 1.0);
    let down = |v: f32| (v - amt).clamp(0.0, 1.0);

    // which sections
    if has(&t, &["whole song", "everything", "all sections", "throughout", "every section", "entire song"]) {
        c.sections = vec!["all".into()];
    } else {
        // "choruses like X, verses stay as they are": a section named in a
        // clause that says to leave it alone isn't a target
        let keep_words = ["stay", "stays", "leave", "keep", "not", "don't", "dont", "except", "untouched", "alone", "as is", "as they are", "as it is", "same"];
        let clauses: Vec<&str> = t.split([',', ';', '.']).flat_map(|c| c.split(" but ")).collect();
        let mut names: Vec<String> = Vec::new();
        let mut kept: Vec<String> = Vec::new();
        for (n, ..) in &state.sections {
            let l = n.to_lowercase();
            let plural = if l.ends_with('s') { format!("{l}es") } else { format!("{l}s") };
            let forms = [l.as_str(), plural.as_str()];
            let wanted = clauses.iter().any(|cl| has(cl, &forms) && !has(cl, &keep_words));
            if wanted && !names.contains(n) {
                names.push(n.clone());
            }
            if clauses.iter().any(|cl| has(cl, &forms) && has(cl, &keep_words)) && !kept.contains(n) {
                kept.push(n.clone());
            }
        }
        // only exclusions ("leave the verses alone"): every other section
        if names.is_empty() && !kept.is_empty() {
            for (n, ..) in &state.sections {
                if !kept.contains(n) && !names.contains(n) {
                    names.push(n.clone());
                }
            }
        }
        c.sections = names;
    }

    // drummer by name, or by genre
    for st in STYLES {
        if has(&t, &[st.drummer.to_lowercase().as_str()]) {
            c.drummer = Some(st.drummer.into());
        }
    }
    if c.drummer.is_none() {
        for g in crate::groove::GENRES {
            if has(&t, &[g.to_lowercase().as_str()]) && STYLES.iter().find(|s| s.drummer == state.drummer).map(|s| s.genre) != Some(g) {
                c.drummer = STYLES.iter().find(|s| s.genre == g).map(|s| s.drummer.to_string());
            }
        }
    }
    if let Some(d) = &c.drummer {
        did.push(format!("switched to {d}"));
    }

    // tempo: "120 bpm", "faster", "slower"
    let words: Vec<&str> = t.split(|c: char| !c.is_alphanumeric() && c != '/').filter(|w| !w.is_empty()).collect();
    for (i, w) in words.iter().enumerate() {
        let num = w.trim_end_matches("bpm").parse::<f32>().ok();
        if let Some(n) = num
            && (w.ends_with("bpm") || words.get(i + 1) == Some(&"bpm"))
            && (40.0..=240.0).contains(&n) {
                c.tempo = Some(n);
            }
    }
    if c.tempo.is_none() {
        let step = if amt > 0.3 { 20.0 } else if amt < 0.15 { 5.0 } else { 10.0 };
        if has(&t, &["faster", "speed up", "quicker", "up the tempo"]) {
            c.tempo = Some((state.tempo + step).min(240.0));
        } else if has(&t, &["slower", "slow down", "slow it down"]) {
            c.tempo = Some((state.tempo - step).max(40.0));
        }
    }
    if let Some(b) = c.tempo {
        did.push(format!("tempo {b:.0}"));
    }

    // meter, era
    for m in Meter::ALL {
        if t.contains(m.label()) {
            c.meter = Some(m.label().into());
            did.push(m.label().into());
        }
    }
    for e in crate::synth::ERAS.iter() {
        let alt = format!("19{}", e.name);
        let alt2 = format!("20{}", e.name);
        if has(&t, &[e.name, alt.as_str(), alt2.as_str()]) {
            c.era = Some(e.name.into());
            did.push(format!("{} sound", e.name));
        }
    }

    // feel
    if has(&t, &["half time", "half-time", "halftime"]) {
        c.feel = Some("half".into());
    } else if has(&t, &["double time", "double-time"]) {
        c.feel = Some("double".into());
    } else if has(&t, &["normal time", "normal feel"]) {
        c.feel = Some("normal".into());
    }

    // intensity words
    let heavy = has(&t, &["heavier", "heavy", "harder", "bigger", "huge", "massive", "pound", "smash", "aggressive", "angrier", "trashy", "wild"]);
    let gentle = has(&t, &["gentler", "gentle", "lighter", "light", "delicate", "mellow", "chill", "calmer", "calm"]);
    if heavy || has(&t, &["louder", "loud"]) {
        c.loudness = Some(up(cur.loudness));
    }
    if gentle || has(&t, &["softer", "quieter", "quiet", "soft"]) {
        c.loudness = Some(down(cur.loudness));
    }
    if has(&t, &["busier", "busy", "more complex", "complex", "more notes", "intricate", "flashier", "flashy"]) {
        c.complexity = Some(up(cur.complexity));
    }
    if has(&t, &["simpler", "simple", "sparse", "sparser", "fewer notes", "minimal", "stripped", "basic", "less busy"]) {
        c.complexity = Some(down(cur.complexity));
    }
    if has(&t, &["more fills", "bigger fills", "longer fills", "lots of fills", "flashier"]) || (heavy && !has(&t, &["no fills", "fewer fills"])) {
        c.fills = Some(up(cur.fills));
    }
    if has(&t, &["fewer fills", "less fills", "no fills", "smaller fills"]) {
        c.fills = Some(if has(&t, &["no fills"]) { 0.0 } else { down(cur.fills) });
    }
    if has(&t, &["swing", "swingy", "shuffle", "triplet feel", "bouncy", "bounce"]) && !has(&t, &["no swing", "less swing"]) {
        c.swing = Some(up(cur.swing).max(0.3));
    }
    if has(&t, &["straight", "no swing", "less swing", "unswung"]) {
        c.swing = Some(if has(&t, &["less swing"]) { down(cur.swing) } else { 0.0 });
    }
    if has(&t, &["more ghost", "ghost notes", "ghostier", "ghosty"]) && !has(&t, &["no ghost", "fewer ghost", "less ghost"]) {
        c.ghost_notes = Some(up(cur.ghost));
    }
    if has(&t, &["no ghost", "fewer ghost", "less ghost"]) {
        c.ghost_notes = Some(down(cur.ghost));
    }
    if has(&t, &["laid back", "laid-back", "lazy", "behind the beat", "drag", "relaxed", "loping"]) {
        c.push_pull = Some((cur.push - amt * 2.0).max(-1.0));
    }
    if has(&t, &["pushed", "pushy", "push it", "ahead of the beat", "urgent", "more urgent", "rushing", "driving", "on top of the beat"]) {
        c.push_pull = Some((cur.push + amt * 2.0).min(1.0));
    }
    if has(&t, &["open hat", "open hats", "washy", "open hi-hat", "sloshy", "trashy"]) {
        c.hat_open = Some(up(cur.hat_open));
    }
    if has(&t, &["tight hat", "tight hats", "closed hat", "closed hats", "crisp", "crisper"]) {
        c.hat_open = Some(down(cur.hat_open));
    }
    if has(&t, &["loose", "looser", "sloppy", "human", "humanize", "messy", "ramshackle", "lo-fi", "lofi", "garage"]) {
        c.humanize = Some(up(cur.humanize));
    }
    if has(&t, &["tight", "tighter", "robotic", "quantized", "machine", "mechanical", "precise", "locked"]) && !has(&t, &["tight hat", "tight hats"]) {
        c.humanize = Some(down(cur.humanize));
    }
    if has(&t, &["more variation", "restless", "varied", "keep changing", "evolving"]) {
        c.bar_variation = Some(up(cur.variation));
    }
    if has(&t, &["repetitive", "same every bar", "steady", "hypnotic", "motorik"]) {
        c.bar_variation = Some(down(cur.variation));
    }
    if has(&t, &["dynamic", "more dynamics", "accents", "accented"]) {
        c.dynamics = Some(up(cur.dynamics));
    }
    if has(&t, &["even", "flat", "consistent", "compressed"]) {
        c.dynamics = Some(down(cur.dynamics));
    }

    // parts
    let part_now = |p: &crate::groove::Part| if p.on { p.var as i32 } else { 0 };
    if has(&t, &["ride", "on the ride"]) && !has(&t, &["no ride"]) {
        c.cymbals = Some(part_now(&cur.cymbals).max(2));
        c.hihat = Some(-1);
    }
    if has(&t, &["no hats", "no hi-hat", "no hihat", "lose the hats"]) {
        c.hihat = Some(-1);
    }
    if has(&t, &["toms", "tom", "tribal", "floor tom", "floor toms", "jungle"]) && !has(&t, &["no toms"]) {
        c.toms = Some(if has(&t, &["tribal", "tom groove", "floor tom", "floor toms", "jungle"]) { 3 } else { (part_now(&cur.toms) + 1).min(4) });
    }
    if has(&t, &["no toms"]) {
        c.toms = Some(-1);
    }
    for (w, p) in [("tambourine", PercKind::Tambourine), ("shaker", PercKind::Shaker), ("clap", PercKind::Clap), ("claps", PercKind::Clap), ("handclap", PercKind::Clap), ("cowbell", PercKind::Cowbell), ("congas", PercKind::Congas), ("conga", PercKind::Congas)] {
        if has(&t, &[w]) {
            c.percussion_sound = Some(p.label().into());
            c.percussion = Some(part_now(&cur.perc).max(1));
        }
    }
    if has(&t, &["no percussion", "no tambourine", "no shaker", "no cowbell"]) {
        c.percussion = Some(-1);
        c.percussion_sound = None;
    }
    if has(&t, &["crash in", "crash on the one", "crash at the start"]) {
        c.crash_on_entry = Some(true);
    }
    if has(&t, &["count in", "count-in", "count me in"]) {
        c.count_in = Some(true);
    }
    if has(&t, &["hard stop", "stop dead", "end on a stop", "stop at the end"]) {
        c.ending = Some("stop".into());
    } else if has(&t, &["fill into", "fill at the end"]) {
        c.ending = Some("fill".into());
    }

    // a famous musician or band named: their kind of feel, unless the words
    // say otherwise ("like Bonham but quieter")
    if let Some(inf) = influences::find(&t) {
        apply_influence(&mut c, inf, state.drummer);
        did.push(format!("in the style of {}: {}", inf.who, inf.sound));
        if c.drummer.is_some() {
            did.push(format!("played by {}, whose patterns are their own", inf.drummer));
        }
    }
    let touched = [c.loudness, c.complexity, c.fills, c.swing, c.ghost_notes, c.push_pull, c.hat_open, c.humanize, c.bar_variation, c.dynamics]
        .iter()
        .any(Option::is_some)
        || [c.cymbals, c.hihat, c.toms, c.percussion].iter().any(Option::is_some)
        || c.feel.is_some()
        || c.crash_on_entry.is_some()
        || c.count_in.is_some()
        || c.ending.is_some();
    c.reply = if !touched && did.is_empty() {
        "I didn't catch anything I can change there. Try words like louder, busier, laid back, more ghost notes, open hats, tom groove, half time, 7/8, 70s or a drummer's name, or switch to Local AI or Claude for looser descriptions.".into()
    } else if did.is_empty() {
        "Done. See what changed below.".into()
    } else {
        format!("Done: {}.", did.join(", "))
    };
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> State {
        let st = &STYLES[0];
        let p = Perf::for_style(st);
        State {
            drummer: st.drummer,
            tempo: 120.0,
            era: "90s".into(),
            selected: 1,
            sections: vec![("Verse".into(), 8, Meter::Four, p.clone()), ("Chorus".into(), 8, Meter::Four, p)],
        }
    }

    #[test]
    fn builtin_understands_common_requests() {
        let s = state();
        assert_eq!(builtin(&s, "bigger choruses").sections, vec!["Chorus".to_string()]);
        assert_eq!(builtin(&s, "choruses like Dave Grohl, verses stay as they are").sections, vec!["Chorus".to_string()]);
        assert_eq!(builtin(&s, "louder, but leave the verse alone").sections, vec!["Chorus".to_string()]);
        let c = builtin(&s, "make the chorus a lot louder and busier with more ghost notes, laid back, at 96 bpm");
        assert_eq!(c.sections, vec!["Chorus".to_string()]);
        assert!(c.loudness.unwrap() > 0.8 && c.complexity.unwrap() > 0.7);
        assert!(c.ghost_notes.unwrap() > 0.5 && c.push_pull.unwrap() < 0.0);
        assert_eq!(c.tempo, Some(96.0));
        let c = builtin(&s, "whole song in 7/8 with a 70s sound and tribal toms");
        assert_eq!(c.sections, vec!["all".to_string()]);
        assert_eq!(c.meter.as_deref(), Some("7/8"));
        assert_eq!(c.era.as_deref(), Some("70s"));
        assert_eq!(c.toms, Some(3));
        let c = builtin(&s, "switch to Ansel");
        assert_eq!(c.drummer.as_deref(), Some("Ansel"));
        let c = builtin(&s, "what's the weather");
        assert_eq!(c, Changes { reply: c.reply.clone(), ..Default::default() });
    }

    #[test]
    fn schema_is_strict_and_lists_every_drummer() {
        let s = schema();
        assert_eq!(s["additionalProperties"], false);
        assert_eq!(s["properties"]["drummer"]["anyOf"][0]["enum"].as_array().unwrap().len(), STYLES.len());
        let keys: Vec<&String> = s["properties"].as_object().unwrap().keys().collect();
        assert_eq!(keys.last().map(|k| k.as_str()), Some("reply"), "reply must come after the decisions");
        assert_eq!(s["required"].as_array().unwrap().len(), keys.len());
        // every property the schema offers is a field Changes reads
        let c: Changes = serde_json::from_value(json!({ "reply": "x", "tempo": 100, "kick_snare": -1, "sections": ["all"] })).unwrap();
        assert_eq!(c.kick_snare, Some(-1));
        for k in s["properties"].as_object().unwrap().keys() {
            let v = json!({ "reply": "x", k.as_str(): null });
            assert!(serde_json::from_value::<Changes>(v).is_ok(), "{k}");
        }
    }

    #[test]
    fn moves_are_relative_to_each_section() {
        let st = &STYLES[0];
        let mut p = Perf::for_style(st);
        p.loudness = 0.5;
        p.toms = crate::groove::Part { on: true, var: 1 };
        let mv = |c: &str, d: &str| Move { control: c.into(), direction: d.into() };
        apply_moves(&mut p, &[mv("loudness", "much more"), mv("toms", "more"), mv("hihat", "off"), mv("laid_back", "more"), mv("nonsense", "more")]);
        assert!((p.loudness - 0.85).abs() < 1e-4);
        assert_eq!((p.toms.on, p.toms.var), (true, 2));
        assert!(!p.hihat.on);
        assert!(p.push < 0.0);
        let c = parse_changes(r#"{"moves":[{"control":"fills","direction":"more"}],"feel":null,"reply":"ok"}"#).unwrap();
        assert_eq!(c.moves.len(), 1);
        assert!(local_prompt(&state()).len() < 2000, "the local prompt must stay small");
    }

    #[test]
    fn famous_styles_pick_a_roster_drummer_and_feel() {
        let s = state();
        let c = builtin(&s, "play the choruses like John Bonham but a bit quieter");
        assert_eq!(c.drummer.as_deref(), Some("Rufus"));
        assert_eq!(c.era.as_deref(), Some("70s"));
        assert_eq!(c.sections, vec!["Chorus".to_string()]);
        assert!(c.push_pull.unwrap() < 0.0, "Bonham sits behind the beat");
        assert!(c.loudness.unwrap() < 0.9, "'a bit quieter' wins over the style's loudness");
        assert!(c.reply.contains("John Bonham"));
        let soft = builtin(&s, "like Stewart Copeland but softer").loudness.unwrap();
        assert!((soft - (0.7 - 0.22)).abs() < 1e-3, "softer than Copeland's 0.7, got {soft}");
        assert_eq!(builtin(&s, "nirvana verse").drummer.as_deref(), Some("Julius"));
        assert_eq!(builtin(&s, "something like guided by voices").drummer.as_deref(), Some("Hollis"));
        for inf in influences::INFLUENCES {
            assert!(STYLES.iter().any(|st| st.drummer == inf.drummer), "{}: no drummer {}", inf.who, inf.drummer);
            assert!(crate::synth::ERAS.iter().any(|e| e.name == inf.era), "{}: no era {}", inf.who, inf.era);
            assert!(inf.v.iter().all(|x| (-1.0..=1.0).contains(x)));
            for n in inf.names {
                assert_eq!(influences::find(n).map(|i| i.who), Some(inf.who), "{n} finds someone else");
            }
        }
    }

    #[test]
    fn parses_fenced_json_from_small_models() {
        let c = parse_changes("Sure!\n```json\n{\"reply\":\"ok\",\"loudness\":0.9}\n```").unwrap();
        assert_eq!(c.loudness, Some(0.9));
    }
}

