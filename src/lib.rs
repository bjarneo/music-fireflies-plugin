//! Fireflies: a visualizer plugin of Music.
//!
//! A wooden boardwalk runs into a dark forest at night. Tall trunks stand at the left and the right, a small moon
//! shows through a gap in the canopy, and fireflies drift over the boardwalk.
//!
//! - Each firefly belongs to 1 band of the spectrum. The bass flies low near the ground and the treble flies high in
//!   the canopy. A firefly flashes when its band rises, and its glow falls slowly.
//! - Each beat sends a wave of flashes along the boardwalk, from its far end to the viewer, in 1.5 seconds. The wave
//!   also lights the wet planks under it.
//! - The loudness wakes the fireflies and makes them drift faster. A calm part leaves a few lights.
//! - The bass lifts a low mist over the boardwalk.
//! - With no music, a few fireflies drift slowly and blink on their own.
//!
//! Each item gets its own bend of the boardwalk, its own moon and its own paths of the fireflies. A new item moves
//! the boardwalk, the trunks and the fireflies to their new places in 1.5 seconds.
//!
//! The plugin is also a plain Rust library, so `cargo test` runs it with no WebAssembly.

#![cfg_attr(target_arch = "wasm32", no_std)]

use music_vis::math::{TAU, clamp, floor, fract, hash, hash2, lit, mix, noise, sin, smooth, sqrt, unit};
use music_vis::{Canvas, Cover, Input, Layout, Part, Place, Visualizer, flag, ink};

music_vis::export!(Fireflies);

/// The smallest field where the words stand at the bottom left and the controls at the bottom right.
pub const OWN_COLS: u32 = 150;
pub const OWN_ROWS: u32 = 96;
/// The rows of the smallest narrow field where the parts stand in 1 column at the bottom.
pub const TALL_ROWS: u32 = 120;

/// The picture is drawn in units of a frame of 240 by 150 units. The rows of the frame: the line where the far
/// forest meets the ground, the far end of the boardwalk and the bottom of the field.
const FRAME_W: f32 = 240.0;
const FRAME_H: f32 = 150.0;
pub const HORIZON: f32 = 72.0;
pub const FAR_Y: f32 = 79.0;
const BOTTOM: f32 = FRAME_H;
/// The half width of the boardwalk at the bottom of the field, in units.
const HW_NEAR: f32 = 44.0;
/// The depth of 1 plank and the space between 2 posts of the rail, in units of depth. The bottom row of the field
/// is at the depth 1.
const PLANK: f32 = 0.075;
const POST_GAP: f32 = 1.4;
/// The height of a post at the bottom of the field, in units.
const POST_H: f32 = 24.0;

/// The gap in the canopy: its half width and its height at the middle, in units.
const GAP_W: f32 = 48.0;
const GAP_H: f32 = 38.0;
/// The radius of the moon, in units.
const MOON_R: f32 = 4.5;

/// The fireflies. The first `PATH` fireflies hover over the boardwalk, at depths from its far end to the viewer. The
/// others fly at the height of their band: the bass at `BASS_Y`, the treble at `TREBLE_Y`.
pub const FLIES: usize = 360;
pub const PATH: usize = 56;
pub const BASS_Y: f32 = 134.0;
pub const TREBLE_Y: f32 = 14.0;

/// The seconds that the wave of a beat takes from the far end of the boardwalk to the viewer.
pub const WAVE_TIME: f32 = 1.5;
const WAVES: usize = 6;
/// The light of an awake firefly between its flashes: a small dot of its body ink.
const REST: f32 = 0.22;
/// The seconds of the change from 1 item to the next.
pub const FADE_TIME: f32 = 1.5;

/// The trunks: 2 near trunks at the 2 sides of the field, 4 trunks in the middle distance and 7 far trunks.
const TRUNKS: usize = 13;

/// How much room a field has for the parts of the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Room {
    /// The words stand at the bottom left and the controls at the bottom right.
    Wide,
    /// The parts stand in 1 column at the bottom, over the near end of the boardwalk.
    Tall,
    /// The layout of Music.
    Small,
}

pub fn room(cols: u32, rows: u32) -> Room {
    if cols >= OWN_COLS && rows >= OWN_ROWS {
        Room::Wide
    } else if rows >= TALL_ROWS {
        Room::Tall
    } else {
        Room::Small
    }
}

/// Where the frame stands on a field: the cells for 1 unit across and down, and the cells for 1 unit of a thing such
/// as a firefly.
#[derive(Clone, Copy, Debug)]
struct Screen {
    cols: i32,
    rows: i32,
    ux: f32,
    uy: f32,
    s: f32,
}

impl Screen {
    fn new(cols: i32, rows: i32) -> Screen {
        let (ux, uy) = (cols as f32 / FRAME_W, rows as f32 / FRAME_H);
        Screen { cols, rows, ux, uy, s: ux.min(uy) }
    }

    fn col(&self, x: f32) -> i32 {
        floor(x * self.ux) as i32
    }

    fn row(&self, y: f32) -> i32 {
        floor(y * self.uy) as i32
    }

    /// The units at the middle of a cell.
    fn x(&self, col: i32) -> f32 {
        (col as f32 + 0.5) / self.ux
    }

    fn y(&self, row: i32) -> f32 {
        (row as f32 + 0.5) / self.uy
    }
}

/// The shape of the scene for 1 item: the middle of the boardwalk at its far end and at the bottom of the field, its
/// bend, the middle of the gap in the canopy, and the moon.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Geo {
    far_x: f32,
    near_x: f32,
    bend: f32,
    gap_x: f32,
    moon_x: f32,
    moon_y: f32,
}

impl Geo {
    fn of(seed: u32) -> Geo {
        let u = |k: u32| unit(hash2(seed, k));
        let far_x = 120.0 + (u(1) - 0.5) * 44.0;
        let gap_x = far_x + 6.0 + (u(4) - 0.5) * 30.0;
        Geo {
            far_x,
            near_x: 120.0 + (u(2) - 0.5) * 16.0,
            bend: (u(3) - 0.5) * 50.0,
            gap_x,
            moon_x: gap_x + (u(5) - 0.5) * 2.0 * GAP_W * 0.5,
            moon_y: 12.0 + 9.0 * u(6),
        }
    }

    fn mix(a: &Geo, b: &Geo, t: f32) -> Geo {
        Geo {
            far_x: mix(a.far_x, b.far_x, t),
            near_x: mix(a.near_x, b.near_x, t),
            bend: mix(a.bend, b.bend, t),
            gap_x: mix(a.gap_x, b.gap_x, t),
            moon_x: mix(a.moon_x, b.moon_x, t),
            moon_y: mix(a.moon_y, b.moon_y, t),
        }
    }

    /// The middle of the boardwalk at the part `s` of its length on the screen: 0 at the far end, 1 at the bottom.
    fn center(&self, s: f32) -> f32 {
        mix(self.far_x, self.near_x, s) + self.bend * 4.0 * s * (1.0 - s)
    }

    /// The top line of the canopy gap at `x`. The sky shows above it.
    fn gap_edge(&self, x: f32) -> f32 {
        let dx = (x - self.gap_x) / GAP_W;
        GAP_H * (1.0 - dx * dx) + 9.0 * (noise(x * 0.23, 7) - 0.5) + 5.0 * (noise(x * 0.9, 8) - 0.5)
    }
}

/// The part of the length of the boardwalk on the screen at the row `y`: 0 at the far end, 1 at the bottom.
fn along(y: f32) -> f32 {
    (y - FAR_Y) / (BOTTOM - FAR_Y)
}

/// The size of a thing at the row `y` of the ground, against its size at the bottom of the field.
fn scale(y: f32) -> f32 {
    ((y - HORIZON) / (BOTTOM - HORIZON)).max(0.0)
}

/// 1 trunk: the middle of its base, the row of its base, its width, how far it leans for each unit up, and its
/// layer: 0 far, 1 in the middle distance, 2 near.
#[derive(Clone, Copy, Debug)]
struct Trunk {
    x: f32,
    base: f32,
    w: f32,
    lean: f32,
    layer: u8,
}

impl Trunk {
    fn of(seed: u32, geo: &Geo, j: usize) -> Trunk {
        let u = |k: u32| unit(hash2(seed, 100 + j as u32 * 8 + k));
        let lean = (u(3) - 0.5) * 0.08;
        let mut trunk = match j {
            0 => Trunk { x: 6.0 + 8.0 * u(0), base: 170.0, w: 20.0 + 6.0 * u(1), lean: 0.02 + lean, layer: 2 },
            1 => Trunk { x: 228.0 + 8.0 * u(0), base: 170.0, w: 22.0 + 8.0 * u(1), lean: -0.03 + lean, layer: 2 },
            2..=5 => {
                const SLOTS: [f32; 4] = [34.0, 62.0, 176.0, 204.0];
                let base = 90.0 + 12.0 * u(2);
                Trunk { x: SLOTS[j - 2] + (u(0) - 0.5) * 14.0, base, w: 5.0 + 4.0 * u(1), lean, layer: 1 }
            }
            _ => {
                let x = 20.0 + (j - 6) as f32 * 32.0 + (u(0) - 0.5) * 18.0;
                Trunk { x, base: HORIZON + 2.0 + 5.0 * u(2), w: 1.6 + 1.4 * u(1), lean: lean * 0.5, layer: 0 }
            }
        };
        if trunk.layer < 2 && trunk.base > FAR_Y {
            // A trunk does not stand on the boardwalk. It moves out to the side of the boardwalk where it is.
            let y = trunk.base;
            let (mid, half) = (geo.center(along(y)), HW_NEAR * scale(y) + trunk.w);
            if (trunk.x - mid).abs() < half {
                trunk.x = if trunk.x < mid { mid - half } else { mid + half };
            }
        }
        trunk
    }

    fn mix(a: &Trunk, b: &Trunk, t: f32) -> Trunk {
        Trunk { x: mix(a.x, b.x, t), base: mix(a.base, b.base, t), w: mix(a.w, b.w, t), lean: mix(a.lean, b.lean, t), layer: b.layer }
    }
}

/// Where a firefly is, in units of the frame, the part of the boardwalk that it hovers over, or -1, and how near it
/// is to the viewer. 1 is the size of a firefly at the middle of the field.
#[derive(Clone, Copy, Debug, Default)]
struct Spot {
    x: f32,
    y: f32,
    depth: f32,
    near: f32,
}

/// The band of a firefly: 0 is the deepest bass and 1 the highest treble. The fireflies over the boardwalk fly low,
/// so they have the bass and the low mids.
pub fn band_of(i: usize) -> f32 {
    let u = unit(hash(i as u32 * 5 + 11));
    if i < PATH { 0.45 * u } else { u }
}

/// The loudness from which a firefly is awake, 0 to 1.
fn wake_of(i: usize) -> f32 {
    unit(hash(i as u32 * 5 + 12))
}

/// The rise of its band that makes a firefly flash.
fn threshold_of(i: usize) -> f32 {
    0.03 + 0.08 * unit(hash(i as u32 * 5 + 13))
}

/// The blinks of a firefly on its own, for each second.
fn blink_rate_of(i: usize) -> f32 {
    0.15 + 0.2 * unit(hash(i as u32 * 5 + 14))
}

/// The place of the firefly `i` for the item `seed` at the phase `phase` of the drift.
fn spot_of(seed: u32, geo: &Geo, i: usize, phase: f32) -> Spot {
    let h = |k: u32| unit(hash2(seed, i as u32 * 16 + k));
    // The firefly flies on a loop of 2 sines for each axis. Their counts of turns are whole numbers, so the loop is
    // the same again when the phase wraps.
    let k1 = 1.0 + floor(h(0) * 2.0);
    let k2 = k1 + 1.0 + floor(h(1) * 2.0);
    let wx = 0.65 * sin(k1 * phase + TAU * h(2)) + 0.35 * sin(k2 * phase + TAU * h(3));
    let wy = 0.6 * sin(k2 * phase + TAU * h(4)) + 0.4 * sin(k1 * phase + TAU * h(5));
    if i < PATH {
        // More fireflies hover over the near part of the boardwalk, where it is wide.
        let s = sqrt((i as f32 + 0.15 + 0.7 * h(6)) / PATH as f32);
        let deck = FAR_Y + s * (BOTTOM - FAR_Y);
        let k = scale(deck);
        let side = (h(7) * 2.8 - 1.4) * HW_NEAR * k;
        let x = geo.center(s) + side + wx * 6.0 * k;
        let y = deck - (3.0 + 15.0 * h(8)) * k + wy * 3.0 * k;
        Spot { x, y, depth: s, near: 0.45 + 1.3 * k }
    } else {
        let band = band_of(i);
        let x = -6.0 + h(6) * (FRAME_W + 12.0) + wx * (5.0 + 8.0 * h(7));
        let y = mix(BASS_Y, TREBLE_Y, band) + (h(8) - 0.5) * 26.0 + wy * (3.0 + 4.0 * h(9));
        Spot { x, y, depth: -1.0, near: mix(1.35, 0.6, band) * (0.75 + 0.5 * h(10)) }
    }
}

/// The state of 1 firefly.
#[derive(Clone, Copy, Debug)]
struct Fly {
    /// The light of a flash of its band or of a blink on its own. It falls slowly.
    glow: f32,
    /// The light of the wave of a beat.
    wave: f32,
    /// The level of its band, smoothed. A level above it is a rise.
    follow: f32,
    /// The seconds until the firefly can flash again.
    cool: f32,
    /// The clock of the blinks on its own. It wraps at 1.
    blink: f32,
    /// Whether the firefly is awake, 0 to 1.
    here: f32,
    /// The place of the firefly in this frame.
    spot: Spot,
}

const FLY: Fly = Fly { glow: 0.0, wave: 0.0, follow: 0.0, cool: 0.0, blink: 0.0, here: 0.0, spot: SPOT };
const SPOT: Spot = Spot { x: 0.0, y: 0.0, depth: -1.0, near: 1.0 };

/// The inks of the picture. They differ between a dark theme and a light theme.
struct Look {
    /// The trunks and the gaps between the planks.
    shade: u8,
    /// The edge of a trunk at the side of the moon, and the rail.
    rim: u8,
    sky: u8,
    moon: u8,
    mist: u8,
    /// The core of a firefly in a flash, its body, and its halo.
    hot: u8,
    body: u8,
    halo: u8,
}

impl Look {
    fn of(light: bool) -> Look {
        if light {
            Look {
                shade: ink::FG_DIM,
                rim: ink::FG,
                sky: ink::BLUE_DIM,
                moon: ink::YELLOW,
                mist: ink::BLUE_DIM,
                hot: ink::GREEN,
                body: ink::GREEN,
                halo: ink::YELLOW_DIM,
            }
        } else {
            Look {
                shade: ink::GROUND,
                rim: ink::DIM,
                sky: ink::BLUE_DIM,
                moon: ink::FG,
                mist: ink::BLUE_DIM,
                hot: ink::YELLOW,
                body: ink::GREEN,
                halo: ink::GREEN_DIM,
            }
        }
    }
}

pub struct Fireflies {
    /// The phase of the drift of the fireflies. A louder sound makes it turn faster. It wraps at 1 turn.
    phase: f32,
    /// The phase of the drift of the mist. It wraps at 1 turn.
    mist_phase: f32,
    /// The loudness and the level of the bass, smoothed. They rise fast and fall slowly.
    loud: f32,
    bass: f32,
    /// The age of the waves of the last beats, in seconds. A negative age is no wave.
    waves: [f32; WAVES],
    flies: [Fly; FLIES],
    /// The seed of the item, the seed of the item before, and the change to the new item, 0 to 1. 1: only the new
    /// item shows.
    seed: u32,
    old: u32,
    fade: f32,
    started: bool,
}

/// The seed of the picture of an item: a hash of its title and its artist.
fn seed_of(input: &Input) -> u32 {
    let mut seed = 0x811c_9dc5u32;
    for text in [input.title.as_str(), "\n", input.artist.as_str()] {
        for byte in text.bytes() {
            seed = (seed ^ u32::from(byte)).wrapping_mul(0x0100_0193);
        }
    }
    hash(seed)
}

/// The place on the screen of the front of a wave of the age `age`: 0 at the far end of the boardwalk, 1 at the
/// bottom. The front moves faster as it comes near, as a thing that comes near in a picture with depth.
pub fn front(age: f32) -> f32 {
    let t = age / WAVE_TIME;
    0.5 * t + 0.5 * t * t
}

impl Fireflies {
    /// The shape of the scene in this frame, from the item before to the new item.
    fn geo(&self) -> Geo {
        let t = smooth(0.0, 1.0, self.fade);
        if t >= 1.0 { Geo::of(self.seed) } else { Geo::mix(&Geo::of(self.old), &Geo::of(self.seed), t) }
    }

    /// The place of the firefly `i` at the phase `phase`, from the item before to the new item.
    fn spot(&self, i: usize, phase: f32) -> Spot {
        let t = smooth(0.0, 1.0, self.fade);
        let new = spot_of(self.seed, &Geo::of(self.seed), i, phase);
        if t >= 1.0 {
            return new;
        }
        let old = spot_of(self.old, &Geo::of(self.old), i, phase);
        Spot { x: mix(old.x, new.x, t), y: mix(old.y, new.y, t), depth: mix(old.depth, new.depth, t), near: mix(old.near, new.near, t) }
    }

    fn trunk(&self, geo: &Geo, j: usize) -> Trunk {
        let t = smooth(0.0, 1.0, self.fade);
        let new = Trunk::of(self.seed, geo, j);
        if t >= 1.0 { new } else { Trunk::mix(&Trunk::of(self.old, geo, j), &new, t) }
    }

    /// The part of the fireflies that are awake at the smoothed loudness.
    fn awake(&self) -> f32 {
        0.14 + 0.86 * smooth(0.04, 0.6, self.loud)
    }

    /// Move the state by the time of 1 frame.
    fn step(&mut self, input: &Input) {
        let seed = seed_of(input);
        if !self.started {
            (self.seed, self.old, self.fade, self.started) = (seed, seed, 1.0, true);
        } else if seed != self.seed {
            // A new item moves the scene to its new shape. A change in the middle of a change starts from the shape
            // that shows the most.
            self.old = if self.fade < 0.5 { self.old } else { self.seed };
            (self.seed, self.fade) = (seed, 0.0);
        }
        if input.has(flag::STILL) {
            // A still frame has no time and no bands. It shows the forest at a good moment, with no motion.
            (self.loud, self.bass, self.fade) = (0.5, 0.35, 1.0);
            self.phase = TAU * unit(self.seed);
            self.mist_phase = 1.0;
            self.waves = [-1.0; WAVES];
            let awake = self.awake();
            for i in 0..FLIES {
                let u = unit(hash2(self.seed, i as u32 + 9000));
                let fly = &mut self.flies[i];
                fly.here = if wake_of(i) < awake { 1.0 } else { 0.0 };
                fly.glow = if u > 0.82 {
                    0.9
                } else if u > 0.55 {
                    0.5
                } else {
                    0.15
                };
                fly.wave = 0.0;
            }
            self.place();
            return;
        }
        let dt = input.dt;
        // The loudness and the bass rise at once and fall in about half a second.
        let rise = |now: f32, to: f32, down: f32| if to > now { to } else { now + (to - now) * clamp(dt * down, 0.0, 1.0) };
        self.loud = rise(self.loud, input.loudness, 1.5);
        let bass = (0..6).map(|k| input.level_at(k as f32 / 48.0)).sum::<f32>() / 6.0;
        self.bass = rise(self.bass, bass, 2.0);
        self.phase += dt * (0.08 + 0.5 * self.loud);
        self.mist_phase += dt * (0.06 + 0.2 * self.bass);
        // The drift is a loop with whole numbers of turns, so it wraps at 1 turn with no jump.
        if self.phase >= TAU {
            self.phase -= TAU;
        }
        if self.mist_phase >= TAU {
            self.mist_phase -= TAU;
        }
        self.fade = (self.fade + dt / FADE_TIME).min(1.0);

        // The fronts of the waves before and after this frame. A firefly that the front passed flashes.
        let mut fronts = [(2.0f32, 2.0f32); WAVES];
        for (wave, pass) in self.waves.iter_mut().zip(fronts.iter_mut()) {
            if *wave < 0.0 {
                continue;
            }
            let before = front(*wave);
            *wave += dt;
            *pass = (before, front(*wave));
            if *wave > WAVE_TIME * 1.4 {
                *wave = -1.0;
            }
        }
        if input.beat() {
            // A beat starts a wave at the far end. It takes the place of the oldest wave.
            let mut slot = 0;
            for k in 1..WAVES {
                let age = |w: f32| if w < 0.0 { f32::MAX } else { w };
                if age(self.waves[k]) > age(self.waves[slot]) {
                    slot = k;
                }
            }
            self.waves[slot] = 0.0;
            fronts[slot] = (-0.01, 0.0);
        }

        let awake = self.awake();
        let geo = self.geo();
        for i in 0..FLIES {
            let band = band_of(i);
            let level = input.level_at(band);
            let fly = &mut self.flies[i];
            let lift = level - fly.follow;
            fly.follow += lift * clamp(dt * 4.0, 0.0, 1.0);
            fly.cool -= dt;
            let target = if wake_of(i) < awake { 1.0 } else { 0.0 };
            fly.here += (target - fly.here) * clamp(dt * 1.5, 0.0, 1.0);
            fly.glow -= fly.glow * clamp(dt * 1.8, 0.0, 1.0);
            fly.wave -= fly.wave * clamp(dt * 5.0, 0.0, 1.0);
            fly.blink += dt * blink_rate_of(i);
            if fly.blink >= 1.0 {
                // A blink on its own: a soft light, not a flash.
                fly.blink -= 1.0;
                fly.glow = fly.glow.max(0.55);
            }
            if lift > threshold_of(i) && fly.cool <= 0.0 && fly.here > 0.3 {
                // The band rises: the firefly flashes. A larger rise gives a brighter flash.
                fly.glow = fly.glow.max(clamp(0.5 + lift * 4.0, 0.5, 1.0));
                fly.cool = 0.3 + 0.5 * unit(hash2(i as u32, (fly.follow * 1000.0) as u32));
            }
            // The wave of a beat lights each firefly over the boardwalk that its front passes, awake or not.
            let s = fly.spot.depth;
            if s >= 0.0 && fronts.iter().any(|&(from, to)| s > from && s <= to) {
                fly.wave = 1.0;
            }
        }
        self.place();
        // The band fireflies that fly over the boardwalk take part in the wave too.
        for i in PATH..FLIES {
            let spot = &mut self.flies[i].spot;
            let s = along(spot.y);
            let over = (0.0..=1.0).contains(&s) && (spot.x - geo.center(s)).abs() < HW_NEAR * scale(spot.y) * 1.3;
            spot.depth = if over { s } else { -1.0 };
        }
    }

    /// Put each firefly at its place for the phase of this frame.
    fn place(&mut self) {
        for i in 0..FLIES {
            let mut spot = self.spot(i, self.phase);
            if i >= PATH {
                spot.depth = self.flies[i].spot.depth;
            }
            self.flies[i].spot = spot;
        }
    }

    /// The light of a firefly in this frame, 0 to 1. An awake firefly glows a little between its flashes.
    fn light(&self, i: usize) -> f32 {
        let fly = &self.flies[i];
        (fly.here * fly.glow.max(REST)).max(fly.wave)
    }

    /// The sky in the gap of the canopy, the haze of the far forest and the plants on the ground.
    fn paint_ground(&self, sc: &Screen, geo: &Geo, look: &Look, canvas: &mut Canvas<'_>) {
        let glow_y = HORIZON - 4.0;
        for row in 0..sc.rows {
            let y = sc.y(row);
            let k = scale(y);
            for col in 0..sc.cols {
                let x = sc.x(col);
                let mut cell = ink::GROUND;
                let edge = geo.gap_edge(x);
                if y < edge {
                    // The sky is dark at the top and lighter near the trees. A few stars show in it.
                    let level = 0.1 + 0.28 * smooth(0.0, GAP_H, y);
                    if lit(level, col, row) {
                        cell = look.sky;
                    }
                    if hash2(col as u32, row as u32 ^ 0x51ed).is_multiple_of(173) {
                        cell = ink::FG_DIM;
                    }
                } else if y < HORIZON {
                    // The haze of the far forest glows low round the far end of the boardwalk. Over it the crowns
                    // of the trees are dark, with a few leaves in the light of the moon.
                    let hx = (x - geo.far_x) / 92.0;
                    let hy = (y - glow_y) / 30.0;
                    let haze = 1.0 - hx * hx - hy * hy;
                    if haze > 0.0 && lit(haze * haze * 0.6, col, row) {
                        cell = look.sky;
                    } else {
                        let leaves = smooth(0.62, 0.9, noise(x * 0.17 + 0.5 * noise(y * 0.2, 5) * 9.0, 4));
                        if lit(leaves * 0.26 * (1.0 - smooth(edge, edge + 6.0, y) * 0.5), col, row) {
                            cell = ink::DIM;
                        }
                    }
                } else {
                    // The ground: the end of the haze, and clumps of plants that are thicker near the viewer.
                    let hx = (x - geo.far_x) / 92.0;
                    let hy = (y - glow_y) / 12.0;
                    let haze = 1.0 - hx * hx - hy * hy;
                    let clump = smooth(0.55, 0.9, noise(x * 0.13 + y * 0.9, 3));
                    if haze > 0.0 && lit(haze * haze * 0.6, col, row) {
                        cell = look.sky;
                    } else if lit((0.02 + 0.22 * clump) * (0.3 + 0.7 * k), col, row) {
                        cell = ink::DIM;
                    }
                }
                canvas.set(col, row, cell);
            }
        }
    }

    /// The moon: a thin crescent with a soft glow in the sky round it.
    fn paint_moon(&self, sc: &Screen, geo: &Geo, look: &Look, canvas: &mut Canvas<'_>) {
        // The moon stays round on a narrow field: its radius in cells is the same across and down.
        let r = (MOON_R * sc.s).max(3.5);
        let (mx, my) = (geo.moon_x * sc.ux, geo.moon_y * sc.uy);
        let reach = (r * 2.4) as i32 + 1;
        let (mc, mr) = (floor(mx) as i32, floor(my) as i32);
        for row in mr - reach..=mr + reach {
            for col in mc - reach..=mc + reach {
                let (x, y) = (sc.x(col), sc.y(row));
                if y >= geo.gap_edge(x) {
                    continue;
                }
                let (dx, dy) = ((col as f32 + 0.5 - mx) / r, (row as f32 + 0.5 - my) / r);
                let d = dx * dx + dy * dy;
                // The dark part of the moon is a disc that covers most of it, so a crescent shows.
                let (sx, sy) = (dx - 0.42, dy + 0.3);
                if d < 1.0 && sx * sx + sy * sy > 0.86 {
                    canvas.set(col, row, look.moon);
                } else if (1.0..5.5).contains(&d) && lit(0.45 * (1.0 - d / 5.5), col, row) {
                    canvas.set(col, row, look.sky);
                }
            }
        }
    }

    fn paint_trunk(&self, sc: &Screen, geo: &Geo, look: &Look, trunk: &Trunk, canvas: &mut Canvas<'_>) {
        let last = sc.row(trunk.base).min(sc.rows - 1);
        let moon_right = geo.moon_x > trunk.x;
        for row in 0..=last {
            let y = sc.y(row);
            let up = trunk.base - y;
            // The roots spread at the base.
            let w = trunk.w * (1.0 + 0.9 * (1.0 - smooth(0.0, 9.0, up)));
            let mid = trunk.x + trunk.lean * up;
            let (c0, c1) = (sc.col(mid - w * 0.5), sc.col(mid + w * 0.5));
            for col in c0..=c1 {
                let cell = match trunk.layer {
                    // A far trunk is thin, and the haze shows through it.
                    0 if !lit(0.7, col, row) => continue,
                    // A near trunk has streaks of bark in the light of the moon. The streaks are brighter at the side
                    // of the moon.
                    2 => {
                        let across = clamp((sc.x(col) - (mid - w * 0.5)) / w, 0.0, 1.0);
                        let side = if moon_right { across } else { 1.0 - across };
                        let bark = unit(hash((col - c0) as u32 * 31 + 7)) * 0.5 + 0.5 * noise(y * 0.08, col as u32);
                        if lit(bark * (0.18 + 0.4 * side * side), col, row) { look.rim } else { look.shade }
                    }
                    // A trunk in the middle distance is dark, with a little bark in the light.
                    _ if lit(0.08, col, row) => look.rim,
                    _ => look.shade,
                };
                canvas.set(col, row, cell);
            }
            if trunk.layer > 0 {
                // The side of the trunk to the moon catches its light.
                let rim = if moon_right { c1 } else { c0 };
                canvas.set(rim, row, if trunk.layer == 2 { ink::MID } else { look.rim });
            }
        }
    }

    /// The boardwalk: planks in perspective, an edge beam at each side, and a rail with posts. The wave of each beat
    /// lights the planks under its front.
    fn paint_boardwalk(&self, sc: &Screen, geo: &Geo, look: &Look, canvas: &mut Canvas<'_>) {
        let fronts: [f32; WAVES] = core::array::from_fn(|k| if self.waves[k] >= 0.0 { front(self.waves[k]) } else { -9.0 });
        for row in sc.row(FAR_Y).max(0)..sc.rows {
            let y = sc.y(row);
            let s = along(y);
            if s < 0.0 {
                continue;
            }
            let k = scale(y);
            let (mid, half) = (geo.center(s), HW_NEAR * k);
            let depth = 1.0 / k.max(0.01);
            let plank = depth / PLANK;
            // The height of 1 plank in cells. A plank of less than 2 cells shows no gap.
            let tall = (BOTTOM - HORIZON) * k * k * PLANK * sc.uy;
            let gap = tall >= 2.0 && fract(plank) < 0.2;
            let wood = unit(hash(floor(plank) as i32 as u32));
            let light = 0.22 + 0.3 * k + 0.16 * wood;
            let wet = fronts.iter().map(|&f| 1.0 - (s - f).abs() / (0.018 + 0.03 * k)).fold(0.0f32, f32::max);
            let (c0, c1) = (sc.col(mid - half), sc.col(mid + half));
            let beam = (1.2 * k * sc.ux).max(1.0) as i32;
            for col in c0..=c1 {
                let cell = if col - c0 < beam || c1 - col < beam {
                    ink::DIM
                } else if gap {
                    look.shade
                } else if wet > 0.0 && lit(wet * 0.8, col, row) {
                    look.halo
                } else if lit(light, col, row) {
                    ink::MID
                } else {
                    ink::DIM
                };
                canvas.set(col, row, cell);
            }
        }
        // The rail: a post at each `POST_GAP` of depth, and a top rail and a middle rail from post to post.
        for side in [-1.0f32, 1.0] {
            for row in sc.row(FAR_Y).max(0)..sc.rows + sc.row(POST_H) {
                let y = sc.y(row);
                let s = along(y);
                if s < 0.0 {
                    continue;
                }
                let k = scale(y);
                let x = geo.center(s) + side * (HW_NEAR * k + 0.8 * k);
                let thick = (1.4 * k * sc.s).max(1.0) as i32;
                for h in [1.0, 0.5] {
                    let r = sc.row(y - POST_H * k * h);
                    canvas.rect(sc.col(x), r, 1, thick, if h == 1.0 { look.rim } else { ink::DIM });
                }
            }
            let mut depth = 1.0f32;
            loop {
                let y = HORIZON + (BOTTOM - HORIZON) / depth;
                if y < FAR_Y {
                    break;
                }
                let k = scale(y);
                let x = geo.center(along(y)) + side * (HW_NEAR * k + 0.8 * k);
                let w = (2.2 * k * sc.ux).max(1.0) as i32;
                let (top, bottom) = (sc.row(y - POST_H * k), sc.row(y));
                canvas.rect(sc.col(x) - w / 2, top, w, bottom - top + 1, ink::DIM);
                canvas.rect(sc.col(x) - w / 2, top, w, 1, look.rim);
                depth += POST_GAP;
            }
        }
    }

    /// The low mist over the boardwalk. The bass lifts it and makes it thicker.
    fn paint_mist(&self, sc: &Screen, geo: &Geo, look: &Look, canvas: &mut Canvas<'_>) {
        let top = HORIZON + 8.0 - 20.0 * self.bass;
        let bottom = HORIZON + 26.0 + 12.0 * self.bass;
        let thick = 0.05 + 0.36 * self.bass;
        let p = self.mist_phase;
        for row in sc.row(top).max(0)..=sc.row(bottom).min(sc.rows - 1) {
            let y = sc.y(row);
            let profile = smooth(top, top + 7.0, y) * (1.0 - smooth(bottom - 12.0, bottom, y));
            if profile <= 0.0 {
                continue;
            }
            for col in 0..sc.cols {
                let x = sc.x(col);
                // 2 slow waves of mist that drift at 2 speeds. Between their crests the mist is thin.
                let wisp = 0.5 + 0.3 * sin(x * 0.06 + y * 0.18 + p) + 0.2 * sin(x * 0.023 + y * 0.45 - 2.0 * p);
                // The mist is thickest over the far end of the boardwalk.
                let wide = 1.0 - smooth(40.0, 130.0, (x - geo.far_x).abs()) * 0.6;
                if lit(profile * thick * wide * smooth(0.3, 0.95, wisp) * 1.4, col, row) {
                    canvas.set(col, row, look.mist);
                }
            }
        }
    }

    /// The fireflies: first the halos, then the tails and the cores, so a halo does not cover a core.
    fn paint_flies(&self, sc: &Screen, look: &Look, still: bool, canvas: &mut Canvas<'_>) {
        for i in 0..FLIES {
            let v = self.light(i);
            if v < 0.35 {
                continue;
            }
            let spot = self.flies[i].spot;
            let (cx, cy) = (spot.x * sc.ux, spot.y * sc.uy);
            let r = spot.near * sc.s * (0.8 + 2.2 * v);
            let reach = r as i32 + 1;
            let (col, row) = (floor(cx) as i32, floor(cy) as i32);
            for dy in -reach..=reach {
                for dx in -reach..=reach {
                    let (fx, fy) = ((col + dx) as f32 + 0.5 - cx, (row + dy) as f32 + 0.5 - cy);
                    let d = (fx * fx + fy * fy) / (r * r);
                    if d >= 1.0 {
                        continue;
                    }
                    let cell = if v >= 0.72 && d < 0.2 { look.body } else { look.halo };
                    if lit((1.0 - d) * (0.4 + 0.8 * v), col + dx, row + dy) {
                        canvas.set(col + dx, row + dy, cell);
                    }
                }
            }
        }
        let rate = 0.08 + 0.5 * self.loud;
        for i in 0..FLIES {
            let v = self.light(i);
            if v < 0.08 {
                continue;
            }
            let spot = self.flies[i].spot;
            if v >= 0.3 && !still {
                // A dim tail along the path of the last 0.2 seconds.
                for j in 1..=3 {
                    let past = self.spot(i, self.phase - rate * 0.07 * j as f32);
                    let (col, row) = (sc.col(past.x), sc.row(past.y));
                    if canvas.get(col, row) != look.hot && lit(v * (1.0 - 0.25 * j as f32), col, row) {
                        canvas.set(col, row, look.halo);
                    }
                }
            }
            let cell = if v >= 0.72 {
                look.hot
            } else if v >= REST * 0.8 {
                look.body
            } else {
                ink::GREEN_DIM
            };
            let (col, row) = (sc.col(spot.x), sc.row(spot.y));
            canvas.set(col, row, cell);
            // A near firefly in a flash has a core of more than 1 cell.
            if spot.near * sc.s * v > 1.1 {
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    canvas.set(col + dx, row + dy, cell);
                }
            }
        }
    }
}

impl Visualizer for Fireflies {
    const INFO: &'static str = "name = \"Fireflies\"\n\
        version = \"0.1.0\"\n\
        about = \"Fireflies flash with their bands over a forest boardwalk, and each beat sends a wave of light along it.\"\n";

    fn new() -> Fireflies {
        Fireflies {
            phase: 0.0,
            mist_phase: 0.0,
            loud: 0.0,
            bass: 0.0,
            waves: [-1.0; WAVES],
            flies: [FLY; FLIES],
            seed: 0,
            old: 0,
            fade: 1.0,
            started: false,
        }
    }

    fn layout(&self, input: &Input) -> Layout {
        match room(input.cols, input.rows) {
            // The words and a small cover stand at the bottom left, the controls at the bottom right. The forest
            // and the boardwalk have the middle.
            Room::Wide => Layout::standard()
                .place(Part::Cover, Place::BottomLeft)
                .place(Part::Words, Place::BottomLeft)
                .place(Part::Time, Place::BottomRight)
                .place(Part::Transport, Place::BottomRight)
                .place(Part::Next, Place::BottomRight)
                .cover_cells(20),
            // A narrow field has no room for 2 corners. The parts stand in 1 column at the bottom, over the near
            // end of the boardwalk.
            Room::Tall => Layout::standard()
                .hide(Part::Cover)
                .place(Part::Words, Place::Bottom)
                .place(Part::Time, Place::Bottom)
                .place(Part::Transport, Place::Bottom)
                .place(Part::Next, Place::Bottom),
            Room::Small => Layout::standard(),
        }
    }

    fn draw(&mut self, input: &Input, _cover: Option<Cover<'_>>, canvas: &mut Canvas<'_>) {
        canvas.clear(ink::GROUND);
        self.step(input);
        let (cols, rows) = (canvas.cols() as i32, canvas.rows() as i32);
        if cols < 2 || rows < 2 {
            return;
        }
        let sc = Screen::new(cols, rows);
        let look = Look::of(input.light());
        let geo = self.geo();
        self.paint_ground(&sc, &geo, &look, canvas);
        self.paint_moon(&sc, &geo, &look, canvas);
        for j in (2..TRUNKS).rev() {
            let trunk = self.trunk(&geo, j);
            self.paint_trunk(&sc, &geo, &look, &trunk, canvas);
        }
        self.paint_boardwalk(&sc, &geo, &look, canvas);
        self.paint_mist(&sc, &geo, &look, canvas);
        for j in 0..2 {
            let trunk = self.trunk(&geo, j);
            self.paint_trunk(&sc, &geo, &look, &trunk, canvas);
        }
        self.paint_flies(&sc, &look, input.has(flag::STILL), canvas);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use music_vis::{INPUT_SIZE, frame};

    /// An input for a field of `cols` by `rows` cells where each band has the level `level`.
    fn input(cols: u32, rows: u32, level: f32) -> Input {
        let mut input = Input::from_bytes(&[0; INPUT_SIZE]);
        (input.cols, input.rows, input.bands, input.dt) = (cols, rows, 48, 1.0 / 60.0);
        input.flags = flag::PLAYING | flag::ITEM;
        (input.loudness, input.levels, input.peaks) = (level, [level; 64], [level; 64]);
        (input.elapsed, input.duration) = (60.0, 240.0);
        input.title.set("Paper Satellites");
        input.artist.set("Hollow Coast");
        input
    }

    /// An input where only the bands from the part `from` to the part `to` of the spectrum have the level `level`.
    fn bands(from: f32, to: f32, level: f32) -> Input {
        let mut input = input(240, 150, 0.0);
        for band in (from * 48.0) as usize..(to * 48.0) as usize {
            (input.levels[band], input.peaks[band]) = (level, level);
        }
        input.loudness = input.levels[..48].iter().sum::<f32>() / 48.0;
        input
    }

    fn with_beat(input: &Input) -> Input {
        let mut beat = *input;
        beat.flags |= flag::BEAT;
        beat
    }

    /// The cells after `frames` frames of the same input.
    fn run(vis: &mut Fireflies, input: &Input, frames: usize) -> Vec<u8> {
        let mut cells = vec![0u8; (input.cols * input.rows) as usize];
        for _ in 0..frames {
            frame(vis, input, &[], &mut cells);
        }
        cells
    }

    /// The cells with 1 of `inks` in the columns `c0` to `c1` and the rows `r0` to `r1` of a field of 240 columns.
    fn count(cells: &[u8], (c0, c1, r0, r1): (usize, usize, usize, usize), inks: &[u8]) -> usize {
        cells.chunks(240).take(r1).skip(r0).flat_map(|row| &row[c0..c1]).filter(|c| inks.contains(c)).count()
    }

    const ALL: (usize, usize, usize, usize) = (0, 240, 0, 150);
    /// The inks of a lit firefly on a dark theme.
    const LIT: [u8; 2] = [ink::YELLOW, ink::GREEN];

    /// The fireflies that shine at `light` or more.
    fn shining(vis: &Fireflies, light: f32) -> Vec<usize> {
        (0..FLIES).filter(|&i| vis.light(i) >= light).collect()
    }

    #[test]
    fn the_boardwalk_runs_in_perspective_between_trunks_under_a_moon() {
        let cells = run(&mut Fireflies::new(), &input(240, 150, 0.0), 2);
        // The width of the lit planks in a row, between the near trunks.
        let width = |row: usize| {
            let lit: Vec<usize> = (30..205).filter(|&c| cells[row * 240 + c] == ink::MID).collect();
            lit.last().map_or(0, |last| last - lit[0])
        };
        let (far, near) = (width(84), width(146));
        assert!(far > 0 && near > far * 4, "the boardwalk is wider near the viewer: {far} {near}");
        // The near trunks stand at the 2 sides, and their rims catch the light of the moon.
        let rims = |c0, c1| count(&cells, (c0, c1, 0, 70), &[ink::DIM]);
        assert!(rims(0, 30) > 40 && rims(210, 240) > 40, "{} {}", rims(0, 30), rims(210, 240));
        // The moon shows in the sky.
        assert!(count(&cells, (0, 240, 0, 40), &[ink::FG]) >= 8);
    }

    #[test]
    fn the_bass_flies_low_and_the_treble_flies_high() {
        let low = |i: usize| (i >= PATH && band_of(i) < 0.25).then(|| spot_of(1, &Geo::of(1), i, 0.0).y);
        let high = |i: usize| (i >= PATH && band_of(i) > 0.75).then(|| spot_of(1, &Geo::of(1), i, 0.0).y);
        let mean = |ys: Vec<f32>| ys.iter().sum::<f32>() / ys.len() as f32;
        let (bass, treble) = (mean((0..FLIES).filter_map(low).collect()), mean((0..FLIES).filter_map(high).collect()));
        assert!(bass > HORIZON + 30.0 && treble < 45.0, "{bass} {treble}");
        // Only the bass rises: the fireflies that flash are in the low part of the field.
        let mut vis = Fireflies::new();
        run(&mut vis, &bands(0.0, 1.0, 0.1), 200);
        let cells = run(&mut vis, &bands(0.0, 0.2, 0.9), 8);
        let (top, under) = (count(&cells, (0, 240, 0, 60), &[ink::YELLOW]), count(&cells, (0, 240, 90, 150), &[ink::YELLOW]));
        assert!(under > 10 && under > top * 4, "{top} {under}");
        let mut vis = Fireflies::new();
        run(&mut vis, &bands(0.0, 1.0, 0.1), 200);
        let cells = run(&mut vis, &bands(0.8, 1.0, 0.9), 8);
        let (top, under) = (count(&cells, (0, 240, 0, 60), &[ink::YELLOW]), count(&cells, (0, 240, 90, 150), &[ink::YELLOW]));
        assert!(top > 10 && top > under * 4, "{top} {under}");
    }

    #[test]
    fn a_firefly_flashes_when_its_band_rises_and_its_glow_falls_slowly() {
        let mut vis = Fireflies::new();
        run(&mut vis, &input(240, 150, 0.4), 240);
        let before = shining(&vis, 0.72).len();
        run(&mut vis, &input(240, 150, 0.75), 1);
        let flash = shining(&vis, 0.72).len();
        assert!(flash > before + 100, "{before} {flash}");
        // The level stays: after 0.1 seconds most flashes still shine, after 1.5 seconds they are gone.
        run(&mut vis, &input(240, 150, 0.75), 6);
        let soon = shining(&vis, 0.6).len();
        run(&mut vis, &input(240, 150, 0.75), 84);
        let late = shining(&vis, 0.6).len();
        assert!(soon > flash / 2 && late < flash / 4, "{flash} {soon} {late}");
    }

    #[test]
    fn a_beat_sends_a_wave_of_flashes_along_the_boardwalk_to_the_viewer() {
        let calm = input(240, 150, 0.3);
        let mut vis = Fireflies::new();
        run(&mut vis, &calm, 240);
        let depth = |vis: &Fireflies| {
            let lit: Vec<f32> = (0..PATH).filter(|&i| vis.flies[i].wave > 0.9).map(|i| vis.flies[i].spot.depth).collect();
            assert!(!lit.is_empty());
            lit.iter().sum::<f32>() / lit.len() as f32
        };
        run(&mut vis, &with_beat(&calm), 1);
        run(&mut vis, &calm, 29);
        let first = depth(&vis);
        run(&mut vis, &calm, 30);
        let second = depth(&vis);
        assert!(first > 0.1 && second > first + 0.3, "the wave comes near: {first} {second}");
        // The wave lights the planks under its front.
        let cells = run(&mut vis, &calm, 1);
        assert!(count(&cells, ALL, &[ink::GREEN_DIM]) > 0);
        run(&mut vis, &calm, 80);
        assert!(vis.waves.iter().all(|w| *w < 0.0), "the wave ends");
        assert!((0..FLIES).all(|i| vis.flies[i].wave < 0.2));
    }

    #[test]
    fn the_loudness_wakes_the_fireflies_and_makes_them_drift_faster() {
        let awake = |level: f32| {
            let mut vis = Fireflies::new();
            run(&mut vis, &input(240, 150, level), 240);
            let start = vis.phase;
            run(&mut vis, &input(240, 150, level), 60);
            ((0..FLIES).filter(|&i| vis.flies[i].here > 0.5).count(), vis.phase - start)
        };
        let ((calm, slow), (loud, fast)) = (awake(0.05), awake(0.8));
        assert!(calm < FLIES / 4 && loud > FLIES * 9 / 10, "{calm} {loud}");
        assert!(fast > slow * 3.0, "{slow} {fast}");
        let lights = |level: f32| count(&run(&mut Fireflies::new(), &input(240, 150, level), 240), ALL, &LIT);
        assert!(lights(0.8) > lights(0.05) * 3, "{} {}", lights(0.05), lights(0.8));
    }

    #[test]
    fn the_bass_lifts_the_mist() {
        let mist = |input: &Input| {
            let cells = run(&mut Fireflies::new(), input, 120);
            // The mist has the ink of the haze. The haze does not change with the bass.
            let mist = [ink::BLUE_DIM];
            (count(&cells, (0, 240, 62, 80), &mist), count(&cells, (0, 240, 80, 110), &mist))
        };
        let (none_high, none_low) = mist(&bands(0.5, 1.0, 0.4));
        let (bass_high, bass_low) = mist(&bands(0.0, 0.15, 0.9));
        assert!(bass_high > none_high + 100 && bass_low > none_low * 3, "{none_high} {bass_high} {none_low} {bass_low}");
    }

    #[test]
    fn each_item_has_its_own_boardwalk_and_fireflies() {
        let first = input(240, 150, 0.0);
        let cells = run(&mut Fireflies::new(), &first, 1);
        let mut second = first;
        second.title.set("Undertow");
        let other = run(&mut Fireflies::new(), &second, 1);
        let deck = |cells: &[u8]| (0..240).filter(|&c| cells[100 * 240 + c] == ink::MID || cells[100 * 240 + c] == ink::DIM).sum::<usize>();
        assert_ne!(deck(&cells), deck(&other), "the boardwalk bends another way");
    }

    #[test]
    fn a_new_item_moves_the_scene_with_no_jump() {
        let first = input(240, 150, 0.3);
        let mut vis = Fireflies::new();
        run(&mut vis, &first, 60);
        let mut second = first;
        second.title.set("Undertow");
        let before: Vec<Spot> = vis.flies.iter().map(|f| f.spot).collect();
        run(&mut vis, &second, 1);
        let jump = vis.flies.iter().zip(&before).map(|(f, b)| (f.spot.x - b.x).abs() + (f.spot.y - b.y).abs()).fold(0.0, f32::max);
        assert!(jump < 3.0, "no firefly jumps: {jump}");
        run(&mut vis, &second, 100);
        assert_eq!(vis.fade, 1.0);
        let (now, end) = (vis.geo(), Geo::of(vis.seed));
        assert_eq!(now, end);
    }

    #[test]
    fn with_no_music_a_few_fireflies_drift_and_blink() {
        let mut quiet = input(240, 150, 0.0);
        quiet.flags = flag::ITEM;
        let mut vis = Fireflies::new();
        let a = run(&mut vis, &quiet, 300);
        let awake = (0..FLIES).filter(|&i| vis.flies[i].here > 0.5).count();
        assert!(awake > 15 && awake < FLIES / 5, "{awake}");
        let shown = count(&a, ALL, &[ink::GREEN_DIM, ink::GREEN, ink::YELLOW]);
        assert!(shown > 15, "{shown}");
        // They drift, and some of them blink in 10 seconds.
        let b = run(&mut vis, &quiet, 60);
        assert_ne!(a, b);
        let mut blinks = 0;
        for _ in 0..600 {
            run(&mut vis, &quiet, 1);
            blinks = blinks.max(shining(&vis, 0.38).len());
        }
        assert!(blinks >= 2, "{blinks}");
    }

    #[test]
    fn a_still_frame_shows_the_picture_and_does_not_move() {
        let mut still = input(240, 150, 0.0);
        still.flags |= flag::STILL;
        (still.dt, still.bands) = (0.0, 0);
        let mut vis = Fireflies::new();
        let cells = run(&mut vis, &still, 1);
        assert!(count(&cells, ALL, &LIT) > 40);
        assert_eq!(cells, run(&mut vis, &still, 1));
    }

    #[test]
    fn a_light_theme_has_dark_trunks_and_green_fireflies() {
        let mut light = input(240, 150, 0.6);
        light.flags |= flag::LIGHT;
        let cells = run(&mut Fireflies::new(), &light, 120);
        assert!(count(&cells, (0, 30, 0, 70), &[ink::FG_DIM]) > 400);
        assert!(count(&cells, ALL, &[ink::GREEN]) > 50);
    }

    #[test]
    fn a_field_with_room_has_the_layout_of_the_plugin() {
        let layout = Fireflies::new().layout(&input(240, 150, 0.5));
        assert_eq!(layout.slot, [7, 7, 9, 9, 9, 1, 0, 0]);
        assert_eq!((layout.cover, layout.flags), (20, Layout::CALM));
        let tall = Fireflies::new().layout(&input(OWN_COLS - 1, 150, 0.5));
        assert_eq!(&tall.slot[..5], &[0, 8, 8, 8, 8]);
        assert_eq!(Fireflies::new().layout(&input(OWN_COLS - 1, TALL_ROWS - 1, 0.5)), Layout::standard());
    }

    #[test]
    fn a_very_small_field_and_a_very_large_field_draw() {
        for (cols, rows) in [(1, 1), (3, 40), (12, 8), (1024, 1024), (1024, 9)] {
            let mut vis = Fireflies::new();
            let cells = run(&mut vis, &input(cols, rows, 0.8), 2);
            let cells2 = run(&mut vis, &with_beat(&input(cols, rows, 0.8)), 2);
            assert!(cells.iter().chain(&cells2).all(|c| usize::from(*c) < ink::COUNT), "{cols} by {rows}");
        }
    }
}
