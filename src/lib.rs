//! Quest Calm — after a quest is successfully cleared, keep monsters from
//! selecting the hunter (or AI companions) as a target, so the 60-second
//! carve/gather window is peaceful.
//!
//! Quest fields are the ones used by MHGU-Quest-Slowmo:
//!   quest = *(main + 0x188AD90)
//!   +0x50 phase (2 = in progress, 3 = cleared)
//!   +0x52 result (0/3 = success)
//!   +0x55 subphase (<8 for a normal clear)
//!
//! Hate accumulation/update (0xBB7A0 / 0xBBF98) are left to the native game:
//! they only maintain the four hate scores. All target resolution funnels
//! through select (0xC5B14), and target (0xC6E14) commits the result. Gating
//! those two final paths is sufficient and avoids interfering with other
//! plugins that hook the hate-update entry.
//!
//! The select/target hook signatures mirror MHGU-Palico-No-Aggro, which
//! validates the same entries on MHGU 1.4.0 / MHGURecomp.

#![no_std]

extern crate log;

use core::sync::atomic::{AtomicU32, Ordering};
use log::info;

const QUEST_GLOBAL: u32 = 0x0188_AD90;
const QUEST_PHASE: u32 = 0x50;
const QUEST_RESULT: u32 = 0x52;
const QUEST_SUBPHASE: u32 = 0x55;
const PHASE_CLEARED: u8 = 3;

static BASE: AtomicU32 = AtomicU32::new(0);
static FRAMES: AtomicU32 = AtomicU32::new(0);
static WAS_CLEAR: AtomicU32 = AtomicU32::new(0);
static HIT_SELECT: AtomicU32 = AtomicU32::new(0);
static HIT_TARGET: AtomicU32 = AtomicU32::new(0);

#[inline]
fn base() -> u32 {
    BASE.load(Ordering::Relaxed)
}

#[inline]
unsafe fn rd32(a: u32) -> u32 {
    unsafe { core::ptr::read_volatile(a as *const u32) }
}

#[inline]
unsafe fn rd8(a: u32) -> u8 {
    unsafe { core::ptr::read_volatile(a as *const u8) }
}

#[inline]
unsafe fn wr8(a: u32, v: u8) {
    unsafe { core::ptr::write_volatile(a as *mut u8, v) }
}

/// Pointers in Recomp live in the 0x08..0xA8 window; 0x0Cxxxxxx is normal for
/// actors, 0x19xxxxxx for manager/state objects. Same rule as Palico-No-Aggro.
#[inline]
fn valid(p: u32) -> bool {
    p >= 0x0800_0000 && p < 0xA800_0000 && p & 3 == 0
}

/// Byte pointers (the three request fields passed to select) need not be aligned.
#[inline]
fn valid_byte_ptr(p: u32) -> bool {
    p >= 0x0800_0000 && p < 0xA800_0000
}

/// The quest object is a heap/manager object and is not guaranteed to sit in
/// the actor/status window above. QuestSlowmo only checks non-zero; use a
/// broader but still plausible range so a different allocator layout cannot
/// silently disable the mod.
#[inline]
fn plausible_ptr(p: u32) -> bool {
    p >= 0x0100_0000 && p < 0xE000_0000 && p & 3 == 0
}

fn quest_cleared() -> bool {
    let b = base();
    if b == 0 {
        return false;
    }
    let q = unsafe { rd32(b.wrapping_add(QUEST_GLOBAL)) };
    if !plausible_ptr(q) {
        return false;
    }
    if unsafe { rd8(q + QUEST_PHASE) } != PHASE_CLEARED {
        return false;
    }
    let sub = unsafe { rd8(q + QUEST_SUBPHASE) };
    let result = unsafe { rd8(q + QUEST_RESULT) };
    sub < 8 && (result == 0 || result == 3)
}

unsafe fn status(enemy: u32) -> u32 {
    if valid(enemy) {
        unsafe { rd32(enemy + 0x1428) }
    } else {
        0
    }
}

// Native 0xC5B14: validates/selects a target. kind/mode/index are byte
// pointers into the monster's target request. If the native selector picked
// the hunter (1) or an AI companion (2), overwrite the request with "none".
#[forge::hook(offset = 0xc5b14)]
fn select(enemy: u32, kind: u32, mode: u32, index: u32, bank: u32) -> u32 {
    let r = original!(enemy, kind, mode, index, bank);
    if quest_cleared() && valid_byte_ptr(kind) && valid_byte_ptr(mode) && valid_byte_ptr(index) {
        let k = unsafe { rd8(kind) };
        if k == 1 || k == 2 {
            unsafe {
                wr8(kind, 255);
                wr8(mode, 0);
                wr8(index, 0);
            }
            HIT_SELECT.fetch_add(1, Ordering::Relaxed);
        }
    }
    r
}

// Native 0xC6E14: writes the requested target into the monster state and
// calls the selector for kinds 0..4. It returns 0, so the state is what the
// AI later reads. After the native call, force slot 0/1 to "none" (255) if it
// currently points at the hunter or an AI companion. This is a cheap fallback
// for paths that commit state without going through the select hook above.
#[forge::hook(offset = 0xc6e14)]
fn target(enemy: u32, kind: u32, mode: u32, index: u32, bank: u32) -> u32 {
    let r = original!(enemy, kind, mode, index, bank);
    if quest_cleared() && bank < 2 {
        let s = unsafe { status(enemy) };
        if valid(s) {
            let t = unsafe { rd8(s + 0x230 + bank) };
            if t == 1 || t == 2 {
                HIT_TARGET.fetch_add(1, Ordering::Relaxed);
                return original!(enemy, 255, 0, 0, bank);
            }
        }
    }
    r
}

struct QuestCalm;

#[forge::plugin]
impl forge::Plugin for QuestCalm {
    const NAME: &'static str = "MHGURecomp Quest Calm";

    fn new() -> Self {
        let b = forge::mem::text_addr();
        if b != 0 {
            BASE.store(b, Ordering::Relaxed);
            // Accept the stock entry or a Forge trampoline installed by an
            // earlier plugin (Palico-No-Aggro hooks the same two addresses).
            let sigs: [(u32, u32, &str); 2] = [
                (0xc5b14, 0xe92d4ff0, "select"),
                (0xc6e14, 0xe92d4ff0, "target"),
            ];
            let mut ok = [false; 2];
            for (i, (off, want, name)) in sigs.iter().enumerate() {
                let w0 = unsafe { rd32(b + off) };
                let w1 = unsafe { rd32(b + off + 4) };
                let stock = w0 == *want;
                let chained = w0 == 0xe51f_f004 && w1 & 3 == 0;
                if stock || chained {
                    ok[i] = true;
                    info!(
                        "[questcalm] {} at +{:#x}: {}",
                        name,
                        off,
                        if stock { "stock" } else { "chained" }
                    );
                } else {
                    info!(
                        "[questcalm] {} at +{:#x}: unknown entry {:08x} {:08x}",
                        name, off, w0, w1
                    );
                }
            }
            if ok[0] {
                forge::install_hook!(b, select);
            }
            if ok[1] {
                forge::install_hook!(b, target);
            }
            info!(
                "[questcalm] base={:#010x} hooks select={} target={}",
                b, ok[0] as u32, ok[1] as u32
            );
        } else {
            info!("[questcalm] text_addr() returned 0; not installing");
        }
        Self
    }

    fn on_update(&mut self, _dt: f32) {
        let f = FRAMES.fetch_add(1, Ordering::Relaxed) + 1;
        let c = quest_cleared();
        let was = WAS_CLEAR.swap(c as u32, Ordering::Relaxed) != 0;
        if c && !was {
            let b = base();
            let q = unsafe { rd32(b + QUEST_GLOBAL) };
            info!(
                "[questcalm] quest clear detected: q={:#010x} phase={} result={} sub={}",
                q,
                unsafe { rd8(q + QUEST_PHASE) },
                unsafe { rd8(q + QUEST_RESULT) },
                unsafe { rd8(q + QUEST_SUBPHASE) }
            );
        } else if !c && was {
            info!(
                "[questcalm] clear window ended (hits select={} target={})",
                HIT_SELECT.load(Ordering::Relaxed),
                HIT_TARGET.load(Ordering::Relaxed)
            );
        } else if c && f % 600 == 0 {
            info!(
                "[questcalm] clear active: hits select={} target={}",
                HIT_SELECT.load(Ordering::Relaxed),
                HIT_TARGET.load(Ordering::Relaxed)
            );
        }
    }
}
