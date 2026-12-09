//! Famous drummers and bands as *style references*: ask for "Bonham" or
//! "Nirvana" and the closest drummer on the roster plays with that kind of
//! feel (era, loudness, fills, where they sit against the beat...). Only the
//! controls are set. The grooves stay the roster drummer's own original
//! patterns; nothing is transcribed from any recording, and none of these
//! people are affiliated with Session Drummer.

pub struct Influence {
    /// Words that pick it (lowercase, matched as whole words).
    pub names: &'static [&'static str],
    /// How it's shown: the musician and what they're known for playing on.
    pub who: &'static str,
    /// The feel in a few words.
    pub sound: &'static str,
    pub drummer: &'static str,
    pub era: &'static str,
    /// complexity, loudness, fills, swing, ghost notes, push (-1 laid back ..
    /// 1 pushed), hi-hat openness, looseness
    pub v: [f32; 8],
    /// Toms part (-1 off, 0..4), or `KEEP`.
    pub toms: i8,
    pub feel: Option<&'static str>,
}

pub const KEEP: i8 = -9;

const fn inf(
    names: &'static [&'static str],
    who: &'static str,
    sound: &'static str,
    drummer: &'static str,
    era: &'static str,
    v: [f32; 8],
    toms: i8,
    feel: Option<&'static str>,
) -> Influence {
    Influence { names, who, sound, drummer, era, v, toms, feel }
}

//                                                                                       cplx  loud  fill  swng  ghst  push  hat   loose
pub static INFLUENCES: &[Influence] = &[
    // rock
    inf(&["bonham", "john bonham", "led zeppelin", "zeppelin"], "John Bonham (Led Zeppelin)", "huge and heavy, sitting behind the beat, with thunderous fills", "Rufus", "70s", [0.6, 0.9, 0.75, 0.2, 0.45, -0.35, 0.45, 0.55], KEEP, None),
    inf(&["keith moon", "the who"], "Keith Moon (The Who)", "chaotic and cymbal-heavy, fills everywhere, always pushing", "Mason", "60s", [0.85, 0.9, 1.0, 0.1, 0.3, 0.3, 0.65, 0.8], KEEP, None),
    inf(&["ringo", "ringo starr", "the beatles", "beatles"], "Ringo Starr (The Beatles)", "simple, swinging and laid back, with short tasteful fills", "Mason", "60s", [0.35, 0.55, 0.3, 0.12, 0.3, -0.2, 0.5, 0.55], KEEP, None),
    inf(&["charlie watts", "rolling stones", "the stones"], "Charlie Watts (The Rolling Stones)", "spare and relaxed, a little behind the beat, hardly any fills", "Mason", "60s", [0.3, 0.6, 0.2, 0.15, 0.25, -0.3, 0.4, 0.5], KEEP, None),
    inf(&["mitch mitchell", "hendrix", "jimi hendrix"], "Mitch Mitchell (The Jimi Hendrix Experience)", "jazzy and loose, rolling fills all over the groove", "Rufus", "60s", [0.8, 0.8, 0.9, 0.3, 0.5, 0.0, 0.55, 0.6], KEEP, None),
    inf(&["bill ward", "black sabbath", "sabbath"], "Bill Ward (Black Sabbath)", "heavy and swinging, with loose jazzy fills", "Clay", "70s", [0.55, 0.85, 0.7, 0.3, 0.35, -0.2, 0.6, 0.6], KEEP, None),
    inf(&["phil collins", "genesis"], "Phil Collins (Genesis)", "big 80s gated drums with huge tom fills", "Mason", "80s", [0.5, 0.85, 0.8, 0.0, 0.3, 0.0, 0.3, 0.35], 2, None),
    inf(&["taylor hawkins", "foo fighters"], "Taylor Hawkins (Foo Fighters)", "flashy arena rock, busy hats, snappy ghost notes and huge fills", "Oliver", "00s", [0.7, 0.9, 0.9, 0.0, 0.55, 0.35, 0.3, 0.4], KEEP, None),
    // grunge, alternative, heavy
    inf(&["grohl", "dave grohl", "nirvana"], "Dave Grohl (Nirvana)", "pounding and loud, quiet verses into explosive choruses, big snare fills", "Julius", "90s", [0.5, 0.95, 0.8, 0.0, 0.3, 0.2, 0.75, 0.45], KEEP, None),
    inf(&["matt cameron", "soundgarden", "pearl jam"], "Matt Cameron (Soundgarden, Pearl Jam)", "heavy but inventive, at home in odd meters", "Rhett", "90s", [0.65, 0.85, 0.6, 0.0, 0.4, -0.1, 0.6, 0.45], KEEP, None),
    inf(&["dale crover", "melvins"], "Dale Crover (Melvins)", "slow, crushing and behind the beat, with pounding fills", "Wren", "90s", [0.45, 0.95, 0.7, 0.05, 0.25, -0.3, 0.7, 0.55], KEEP, None),
    inf(&["kyuss", "queens of the stone age", "qotsa"], "Kyuss / Queens of the Stone Age", "fuzzed-out desert grooves locked to the riff", "Clay", "90s", [0.5, 0.85, 0.5, 0.05, 0.3, -0.15, 0.65, 0.45], KEEP, None),
    inf(&["danny carey", "tool"], "Danny Carey (Tool)", "complex, polyrhythmic and precise, with tom-heavy patterns", "Ezra", "00s", [0.9, 0.85, 0.85, 0.0, 0.5, 0.0, 0.35, 0.3], 4, None),
    inf(&["bill bruford", "king crimson"], "Bill Bruford (King Crimson)", "crisp, intricate and odd-metered", "Ezra", "70s", [0.85, 0.6, 0.7, 0.0, 0.5, 0.1, 0.25, 0.3], KEEP, None),
    // indie, lo-fi, emo, shoegaze, britpop
    inf(&["guided by voices", "gbv"], "Guided by Voices", "loose, basement-recorded indie rock, all hooks and no polish", "Hollis", "90s", [0.35, 0.7, 0.35, 0.0, 0.2, 0.0, 0.55, 0.75], KEEP, None),
    inf(&["pavement"], "Pavement", "slack, lo-fi and a little off-kilter", "Hollis", "90s", [0.4, 0.6, 0.3, 0.05, 0.2, -0.1, 0.5, 0.8], KEEP, None),
    inf(&["janet weiss", "sleater-kinney", "sleater kinney"], "Janet Weiss (Sleater-Kinney)", "powerful and driving indie rock with big fills", "Hollis", "90s", [0.6, 0.85, 0.65, 0.0, 0.3, 0.15, 0.5, 0.5], KEEP, None),
    inf(&["american football", "cap'n jazz", "capn jazz"], "American Football / Cap'n Jazz", "twinkly Midwest emo, syncopated and dynamic", "Ezra", "90s", [0.6, 0.45, 0.5, 0.0, 0.4, 0.0, 0.35, 0.45], KEEP, None),
    inf(&["my bloody valentine", "mbv", "slowdive"], "My Bloody Valentine / Slowdive", "washy, hypnotic shoegaze drums under walls of guitar", "Juno", "90s", [0.45, 0.7, 0.35, 0.05, 0.2, -0.1, 0.8, 0.5], KEEP, None),
    inf(&["stone roses", "the stone roses", "reni"], "Reni (The Stone Roses)", "shuffling, funky baggy grooves full of ghost notes", "Nell", "90s", [0.65, 0.65, 0.45, 0.25, 0.65, 0.0, 0.5, 0.5], KEEP, None),
    inf(&["oasis", "blur", "britpop"], "Oasis / Blur", "big, straight-ahead Britpop anthem beats", "Nell", "90s", [0.4, 0.8, 0.4, 0.1, 0.25, 0.0, 0.6, 0.45], KEEP, None),
    // punk, post-punk, goth
    inf(&["ramones", "the ramones"], "Ramones", "fast, simple and relentless downstrokes", "Theo", "70s", [0.2, 0.9, 0.1, 0.0, 0.0, 0.2, 0.2, 0.3], KEEP, None),
    inf(&["travis barker", "blink-182", "blink 182", "blink"], "Travis Barker (blink-182)", "fast, tight and flashy pop-punk with busy fills", "Theo", "00s", [0.8, 0.9, 0.85, 0.0, 0.5, 0.4, 0.3, 0.3], KEEP, None),
    inf(&["bad brains", "black flag", "minor threat"], "Bad Brains / Black Flag", "frantic hardcore at full tilt", "Dee", "80s", [0.6, 0.95, 0.5, 0.0, 0.1, 0.5, 0.3, 0.4], KEEP, None),
    inf(&["meg white", "white stripes", "the white stripes"], "Meg White (The White Stripes)", "primal and simple, every hit counts", "Wade", "00s", [0.1, 0.9, 0.2, 0.0, 0.0, 0.0, 0.6, 0.6], KEEP, None),
    inf(&["stephen morris", "joy division", "new order"], "Stephen Morris (Joy Division)", "cold, precise and machine-like, with tribal toms", "Ansel", "80s", [0.35, 0.6, 0.2, 0.0, 0.1, 0.1, 0.2, 0.2], 3, None),
    inf(&["budgie", "siouxsie", "siouxsie and the banshees", "banshees"], "Budgie (Siouxsie and the Banshees)", "tribal, rolling tom patterns in place of the hi-hat", "Ansel", "80s", [0.5, 0.65, 0.35, 0.0, 0.2, 0.0, 0.3, 0.35], 4, None),
    inf(&["larry mullen", "u2"], "Larry Mullen Jr. (U2)", "driving, martial and pushed, with crisp snare", "Ivo", "80s", [0.5, 0.75, 0.35, 0.0, 0.2, 0.3, 0.2, 0.3], KEEP, None),
    inf(&["stewart copeland", "the police"], "Stewart Copeland (The Police)", "busy hi-hat and reggae-rock syncopation, always pushing", "Kofi", "80s", [0.8, 0.7, 0.6, 0.1, 0.6, 0.45, 0.35, 0.4], KEEP, None),
    inf(&["the cure", "bauhaus"], "The Cure / Bauhaus", "dark, steady goth grooves", "Sable", "80s", [0.4, 0.6, 0.25, 0.0, 0.15, 0.0, 0.3, 0.3], KEEP, None),
    inf(&["jaki liebezeit", "krautrock", "motorik", "neu!", "klaus dinger"], "Jaki Liebezeit (Can) / Klaus Dinger (Neu!)", "hypnotic motorik, the same bar forever, never rushing", "Ansel", "70s", [0.4, 0.5, 0.05, 0.0, 0.35, 0.0, 0.3, 0.25], KEEP, None),
    inf(&["ventures", "the ventures", "dick dale", "surf rock"], "The Ventures / Dick Dale", "rumbling surf beats on the floor tom", "Wade", "60s", [0.5, 0.75, 0.5, 0.0, 0.1, 0.2, 0.4, 0.5], 3, None),
    // soul, funk, hip hop, reggae, jazz
    inf(&["clyde stubblefield", "jabo starks", "james brown"], "Clyde Stubblefield (James Brown)", "tight funk on the one, full of ghost notes", "Otis", "60s", [0.7, 0.7, 0.3, 0.1, 0.85, 0.1, 0.3, 0.45], KEEP, None),
    inf(&["chad smith", "red hot chili peppers", "chili peppers", "rhcp"], "Chad Smith (Red Hot Chili Peppers)", "hard-hitting funk rock", "Otis", "90s", [0.7, 0.85, 0.6, 0.05, 0.6, 0.2, 0.4, 0.4], KEEP, None),
    inf(&["tony allen", "fela", "fela kuti", "afrobeat"], "Tony Allen (Fela Kuti)", "layered, rolling Afrobeat grooves with congas", "Otis", "70s", [0.85, 0.6, 0.3, 0.1, 0.7, 0.0, 0.35, 0.5], KEEP, None),
    inf(&["bernard purdie", "purdie"], "Bernard Purdie", "the half-time shuffle, rich with ghost notes", "Della", "70s", [0.6, 0.6, 0.4, 0.45, 0.8, -0.1, 0.35, 0.45], KEEP, Some("half")),
    inf(&["al jackson", "booker t", "stax", "otis redding"], "Al Jackson Jr. (Stax)", "simple, deep-in-the-pocket 60s soul", "Della", "60s", [0.3, 0.55, 0.2, 0.1, 0.3, -0.25, 0.4, 0.4], KEEP, None),
    inf(&["questlove", "the roots"], "Questlove (The Roots)", "crisp, laid-back live hip hop with ghost notes", "Kito", "00s", [0.5, 0.6, 0.2, 0.35, 0.55, -0.3, 0.3, 0.45], KEEP, None),
    inf(&["j dilla", "dilla"], "J Dilla", "lazy, drunken swing, way behind the beat", "Kito", "00s", [0.45, 0.55, 0.1, 0.45, 0.4, -0.6, 0.3, 0.8], KEEP, None),
    inf(&["sly dunbar", "sly and robbie"], "Sly Dunbar (Sly and Robbie)", "tight, modern reggae with crisp syncopation", "Kofi", "80s", [0.55, 0.6, 0.3, 0.15, 0.4, 0.0, 0.3, 0.3], KEEP, None),
    inf(&["carlton barrett", "bob marley", "the wailers", "wailers"], "Carlton Barrett (The Wailers)", "the one drop, relaxed and behind the beat", "Kofi", "70s", [0.45, 0.55, 0.25, 0.3, 0.4, -0.3, 0.3, 0.45], KEEP, None),
    inf(&["elvin jones", "coltrane", "john coltrane"], "Elvin Jones (John Coltrane)", "rolling triplet swing, polyrhythmic and fiery", "Ellis", "60s", [0.9, 0.7, 0.8, 0.65, 0.6, 0.0, 0.5, 0.6], KEEP, None),
    inf(&["art blakey", "jazz messengers"], "Art Blakey (The Jazz Messengers)", "hard-swinging, with big press rolls", "Ellis", "60s", [0.7, 0.8, 0.7, 0.65, 0.5, 0.2, 0.5, 0.5], KEEP, None),
];

/// The first style reference named in the text, if any.
pub fn find(text: &str) -> Option<&'static Influence> {
    let t = text.to_lowercase();
    // longest names first, so "john bonham" wins over a shorter overlap
    let mut best: Option<(&Influence, usize)> = None;
    for inf in INFLUENCES {
        for n in inf.names {
            if super::has(&t, &[n]) && best.is_none_or(|(_, l)| n.len() > l) {
                best = Some((inf, n.len()));
            }
        }
    }
    best.map(|(i, _)| i)
}
