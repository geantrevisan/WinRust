//! A card held with the left button follows the pointer sideways: let go far enough, or thrown with a quick flick, it flies out and
//! is dismissed; before that it returns. Pure: the offset lies on top of the card's own animation (`anim.rs`). The notifications
//! under the calendar use it too (`fly/note_drag.rs`).

use super::anim::ShapeFrame;
use super::spring::{Animated, FOLLOW_SPRING, RETREAT_SPRING};
use std::collections::HashMap;
use std::time::{Duration, Instant};

const FAR: f32 = 0.35; // this part of its width away it goes, however slowly it was moved
const FLICK: f32 = 0.45; // px per ms: faster than this it goes after a short way too
const FLICK_WAY: f32 = 24.0;
const RECENT: Duration = Duration::from_millis(100); // the speed is that of the last moves, not of the whole way

struct Hold { uid: u64, x0: f32, start: f32, moved: bool, trail: Vec<(f32, Instant)> }

impl Hold {
    fn note(&mut self, x: f32, now: Instant) {
        self.trail.retain(|p| now.saturating_duration_since(p.1) <= RECENT);
        self.trail.push((x, now));
    }

    /// How fast the pointer goes, px per ms; 0 when it stood still before letting go.
    fn speed(&self) -> f32 {
        let (Some(a), Some(b)) = (self.trail.first(), self.trail.last()) else { return 0.0 };
        (b.0 - a.0) / (b.1.saturating_duration_since(a.1).as_secs_f32() * 1000.0).max(8.0)
    }
}

/// Whether a card `dx` from its place, let go at `speed`, leaves: far away or thrown, and not on its way back.
fn leaves(dx: f32, speed: f32, w: f32, scale: f32) -> bool {
    let along = speed * dx.signum();
    let quick = FLICK * scale;
    (dx.abs() >= w * FAR && along > -quick) || (dx.abs() >= FLICK_WAY * scale && along >= quick)
}

struct Slide { off: Animated, out: bool }

#[derive(Default)]
pub(crate) struct Swipe { hold: Option<Hold>, slides: HashMap<u64, Slide> }

impl Swipe {
    /// The button went down on a card; one that is still on its way back is caught where it is. A move shorter than `start` px
    /// is still a click.
    pub(crate) fn press(&mut self, uid: u64, x: i32, start: f32, now: Instant) {
        if self.is_out(uid) { return; }
        let off = self.offset(uid, now);
        let moved = off.abs() >= 1.0; // one that is as good as back takes a click again
        self.hold = Some(Hold { uid, x0: x as f32 - off, start, moved, trail: vec![(x as f32, now)] });
    }

    /// The pointer moved. True: the card follows it, so letting go is no click.
    pub(crate) fn drag(&mut self, x: i32, now: Instant) -> bool {
        let Some(h) = self.hold.as_mut() else { return false };
        h.note(x as f32, now);
        let dx = x as f32 - h.x0;
        h.moved |= dx.abs() >= h.start;
        if h.moved { self.slides.insert(h.uid, Slide { off: Animated::new(dx, now), out: false }); }
        h.moved
    }

    /// The button came up at `x`, `w` = the card's width. The card's id and whether it goes; None: it was not dragged.
    pub(crate) fn release(&mut self, x: i32, w: f32, scale: f32, now: Instant, reduced: bool) -> Option<(u64, bool)> {
        self.drag(x, now); // a quick flick ends further than its last move told
        let h = self.hold.take().filter(|h| h.moved)?;
        let s = self.slides.get_mut(&h.uid)?;
        let dx = s.off.value(now);
        s.out = leaves(dx, h.speed(), w, scale);
        let (to, spring) = if s.out { (dx.signum() * w * 1.15, RETREAT_SPRING) } else { (0.0, FOLLOW_SPRING) };
        s.off.go(now, to, (!reduced).then_some(spring));
        Some((h.uid, s.out))
    }

    /// The pointer was taken away: the card goes back to its place.
    pub(crate) fn cancel(&mut self, now: Instant) {
        if let Some(s) = self.hold.take().and_then(|h| self.slides.get_mut(&h.uid)) { s.off.go(now, 0.0, Some(FOLLOW_SPRING)); }
    }

    pub(crate) fn holding(&self) -> bool { self.hold.is_some() }

    /// Off its place: such a card has let go of the dock.
    pub(super) fn slides(&self, uid: u64) -> bool { self.slides.contains_key(&uid) }

    pub(crate) fn any(&self) -> bool { !self.slides.is_empty() }

    /// On its way out: neither the pointer nor its own exit animation touches it any more.
    pub(crate) fn is_out(&self, uid: u64) -> bool { self.slides.get(&uid).is_some_and(|s| s.out) }

    pub(crate) fn moving(&self, now: Instant) -> bool { self.slides.values().any(|s| !s.off.settled(now)) }

    pub(crate) fn offset(&self, uid: u64, now: Instant) -> f32 { self.slides.get(&uid).map_or(0.0, |s| s.off.value(now)) }

    /// Out of sight.
    pub(crate) fn gone(&self, uid: u64, w: f32, now: Instant) -> bool {
        self.slides.get(&uid).is_some_and(|s| s.out && (s.off.settled(now) || s.off.value(now).abs() >= w * 0.98))
    }

    /// Forgets the cards that are out of sight; whether there were any.
    pub(crate) fn drop_gone(&mut self, w: f32, now: Instant) -> bool {
        let before = self.slides.len();
        let gone: Vec<u64> = self.slides.keys().copied().filter(|&uid| self.gone(uid, w, now)).collect();
        for uid in gone { self.slides.remove(&uid); }
        self.slides.len() < before
    }

    /// The frame where the pointer took it, fading on the way out.
    pub(super) fn place(&self, uid: u64, mut f: ShapeFrame, now: Instant) -> ShapeFrame {
        let dx = self.offset(uid, now);
        f.shape.x += dx;
        f.opacity *= 1.0 - (dx / f.shape.w.max(1.0)).powi(2).min(1.0);
        f
    }

    /// Forgets the cards that are gone or back in their place.
    pub(crate) fn tidy(&mut self, now: Instant, lives: impl Fn(u64) -> bool) {
        if self.hold.as_ref().is_some_and(|h| !lives(h.uid)) { self.hold = None; }
        let held = self.hold.as_ref().map(|h| h.uid);
        self.slides.retain(|&uid, s| lives(uid) && (s.out || held == Some(uid) || !s.off.settled(now)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::anim::CardShape;
    use std::time::Duration;

    const W: f32 = 364.0;

    fn frame() -> ShapeFrame { ShapeFrame { shape: CardShape { x: 100.0, y: 0.0, w: W, h: 90.0, r: 14.0 }, opacity: 1.0, content_alpha: 1.0 } }

    fn ms(n: u64) -> Duration { Duration::from_millis(n) }

    #[test]
    fn a_small_move_is_still_a_click() {
        let (now, mut s) = (Instant::now(), Swipe::default());
        s.press(1, 500, 6.0, now);
        assert!(!s.drag(505, now) && !s.drag(495, now));
        assert_eq!(s.release(504, W, 1.0, now, false), None);
        assert!(!s.any() && !s.holding());
        assert!(!s.drag(900, now), "nothing is held");
        // a hand that shakes over the close button still clicks it
        s.press(1, 500, 14.0, now);
        assert_eq!(s.release(510, W, 1.0, now + ms(60), false), None);
    }

    #[test]
    fn far_enough_it_goes_to_either_side_and_fades() {
        for dir in [1, -1] {
            let (now, mut s) = (Instant::now(), Swipe::default());
            s.press(1, 500, 6.0, now);
            let there = now + ms(700); // slowly
            assert!(s.drag(500 + dir * 140, there));
            let f = s.place(1, frame(), there);
            assert_eq!(f.shape.x, 100.0 + (dir * 140) as f32);
            assert!(f.opacity > 0.6 && f.opacity < 1.0);
            let up = there + ms(400); // and it stood still
            assert_eq!(s.release(500 + dir * 140, W, 1.0, up, false), Some((1, true)));
            assert!(s.is_out(1) && !s.gone(1, W, up));
            s.press(1, 500, 6.0, up);
            assert!(!s.holding(), "it can not be caught again");
            let later = up + ms(600);
            assert!(s.gone(1, W, later) && s.place(1, frame(), later).opacity < 0.05);
            s.tidy(later, |_| false);
            assert!(!s.any());
        }
    }

    #[test]
    fn a_quick_flick_goes_after_a_short_way() {
        for dir in [1, -1] {
            let (now, mut s) = (Instant::now(), Swipe::default());
            s.press(1, 500, 6.0, now);
            s.drag(500 + dir * 20, now + ms(20));
            assert_eq!(s.release(500 + dir * 60, W, 1.0, now + ms(60), false), Some((1, true)));
        }
        // so quick that no move came between the two
        let (now, mut s) = (Instant::now(), Swipe::default());
        s.press(1, 500, 6.0, now);
        assert_eq!(s.release(580, W, 1.0, now + ms(50), false), Some((1, true)));
        assert!(s.any() && !s.drop_gone(W, now + ms(50)) && s.drop_gone(W, now + ms(900)) && !s.any());
    }

    #[test]
    fn a_short_way_without_speed_returns_and_so_does_a_card_pulled_back() {
        let (now, mut s) = (Instant::now(), Swipe::default());
        s.press(1, 500, 6.0, now);
        s.drag(560, now + ms(60));
        assert_eq!(s.release(560, W, 1.0, now + ms(500), false), Some((1, false)), "it was held still");
        let (now, mut s) = (Instant::now(), Swipe::default());
        s.press(1, 500, 6.0, now);
        s.drag(740, now + ms(300));
        s.drag(680, now + ms(330));
        assert_eq!(s.release(640, W, 1.0, now + ms(350), false), Some((1, false)), "on its way back");
    }

    #[test]
    fn it_can_be_caught_on_the_way_back() {
        let (now, mut s) = (Instant::now(), Swipe::default());
        s.press(1, 500, 6.0, now);
        s.drag(560, now);
        let up = now + ms(400);
        assert_eq!(s.release(560, W, 1.0, up, false), Some((1, false)));
        let mid = up + ms(40);
        let x = s.offset(1, mid);
        assert!(s.moving(mid) && x > 0.0 && x < 60.0);
        s.press(1, 700, 6.0, mid);
        assert!(s.drag(700, mid) && (s.offset(1, mid) - x).abs() < 0.5, "no jump");
        s.cancel(mid);
        assert!(!s.holding() && !s.is_out(1));
        let nearly = mid + ms(390); // the spring still runs, the eye sees nothing of it
        s.press(1, 500, 6.0, nearly);
        assert!(s.moving(nearly) && s.release(501, W, 1.0, nearly + ms(50), false).is_none(), "a click");
        let later = mid + Duration::from_secs(1);
        assert_eq!(s.place(1, frame(), later), frame());
        s.tidy(later, |_| true);
        assert!(!s.any());
    }

    #[test]
    fn without_animations_it_is_there_at_once() {
        let (now, mut s) = (Instant::now(), Swipe::default());
        s.press(1, 500, 6.0, now);
        assert_eq!(s.release(100, W, 1.0, now, true), Some((1, true)));
        assert!(s.gone(1, W, now) && !s.moving(now));
    }

    #[test]
    fn a_card_taken_away_lets_go_of_the_pointer() {
        let (now, mut s) = (Instant::now(), Swipe::default());
        s.press(1, 500, 6.0, now);
        s.drag(600, now);
        s.tidy(now, |uid| uid == 1);
        assert!(s.holding() && s.any());
        s.tidy(now, |_| false);
        assert!(!s.holding() && !s.any());
    }
}
