//! A card held with the left button follows the pointer sideways: let go past half of its width it flies out and is dismissed,
//! before that it returns. Pure: the offset lies on top of the card's own animation (`anim.rs`).

use super::anim::ShapeFrame;
use super::spring::{Animated, FOLLOW_SPRING, RETREAT_SPRING};
use std::collections::HashMap;
use std::time::Instant;

const START: f32 = 6.0; // a shorter move is still a click

struct Hold { uid: u64, x0: f32, moved: bool }

struct Slide { off: Animated, out: bool }

#[derive(Default)]
pub(super) struct Swipe { hold: Option<Hold>, slides: HashMap<u64, Slide> }

impl Swipe {
    /// The button went down on a card; one that is still on its way back is caught where it is.
    pub(super) fn press(&mut self, uid: u64, x: i32, now: Instant) {
        if self.is_out(uid) { return; }
        self.hold = Some(Hold { uid, x0: x as f32 - self.offset(uid, now), moved: self.slides.contains_key(&uid) });
    }

    /// The pointer moved. True: the card follows it, so letting go is no click.
    pub(super) fn drag(&mut self, x: i32, scale: f32, now: Instant) -> bool {
        let Some(h) = self.hold.as_mut() else { return false };
        let dx = x as f32 - h.x0;
        h.moved |= dx.abs() >= START * scale;
        if h.moved { self.slides.insert(h.uid, Slide { off: Animated::new(dx, now), out: false }); }
        h.moved
    }

    /// The button came up, `w` = the card's width. The card's id and whether it goes; None: it was not dragged.
    pub(super) fn release(&mut self, w: f32, now: Instant, reduced: bool) -> Option<(u64, bool)> {
        let h = self.hold.take().filter(|h| h.moved)?;
        let s = self.slides.get_mut(&h.uid)?;
        let dx = s.off.value(now);
        s.out = dx.abs() >= w * 0.5;
        let (to, spring) = if s.out { (dx.signum() * w * 1.15, RETREAT_SPRING) } else { (0.0, FOLLOW_SPRING) };
        s.off.go(now, to, (!reduced).then_some(spring));
        Some((h.uid, s.out))
    }

    pub(super) fn holding(&self) -> bool { self.hold.is_some() }

    /// Off its place: such a card has let go of the dock.
    pub(super) fn slides(&self, uid: u64) -> bool { self.slides.contains_key(&uid) }

    pub(super) fn any(&self) -> bool { !self.slides.is_empty() }

    /// On its way out: neither the pointer nor its own exit animation touches it any more.
    pub(super) fn is_out(&self, uid: u64) -> bool { self.slides.get(&uid).is_some_and(|s| s.out) }

    pub(super) fn moving(&self, now: Instant) -> bool { self.slides.values().any(|s| !s.off.settled(now)) }

    fn offset(&self, uid: u64, now: Instant) -> f32 { self.slides.get(&uid).map_or(0.0, |s| s.off.value(now)) }

    /// Out of sight.
    pub(super) fn gone(&self, uid: u64, w: f32, now: Instant) -> bool {
        self.slides.get(&uid).is_some_and(|s| s.out && (s.off.settled(now) || s.off.value(now).abs() >= w * 0.98))
    }

    /// The frame where the pointer took it, fading on the way out.
    pub(super) fn place(&self, uid: u64, mut f: ShapeFrame, now: Instant) -> ShapeFrame {
        let dx = self.offset(uid, now);
        f.shape.x += dx;
        f.opacity *= 1.0 - (dx / f.shape.w.max(1.0)).powi(2).min(1.0);
        f
    }

    /// Forgets the cards that are gone or back in their place.
    pub(super) fn tidy(&mut self, now: Instant, lives: impl Fn(u64) -> bool) {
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

    #[test]
    fn a_small_move_is_still_a_click() {
        let (now, mut s) = (Instant::now(), Swipe::default());
        s.press(1, 500, now);
        assert!(!s.drag(505, 1.0, now) && !s.drag(495, 1.0, now));
        assert_eq!(s.release(W, now, false), None);
        assert!(!s.any() && !s.holding());
        assert!(!s.drag(900, 1.0, now), "nothing is held");
    }

    #[test]
    fn past_half_it_goes_to_either_side_and_fades() {
        for dir in [1, -1] {
            let (now, mut s) = (Instant::now(), Swipe::default());
            s.press(1, 500, now);
            assert!(s.drag(500 + dir * 200, 1.0, now));
            let f = s.place(1, frame(), now);
            assert_eq!(f.shape.x, 100.0 + (dir * 200) as f32);
            assert!(f.opacity > 0.6 && f.opacity < 1.0);
            assert_eq!(s.release(W, now, false), Some((1, true)));
            assert!(s.is_out(1) && !s.gone(1, W, now));
            s.press(1, 500, now);
            assert!(!s.holding(), "it can not be caught again");
            let later = now + Duration::from_millis(600);
            assert!(s.gone(1, W, later) && s.place(1, frame(), later).opacity < 0.05);
            s.tidy(later, |_| false);
            assert!(!s.any());
        }
    }

    #[test]
    fn before_half_it_returns_and_can_be_caught_on_the_way() {
        let (now, mut s) = (Instant::now(), Swipe::default());
        s.press(1, 500, now);
        s.drag(600, 1.0, now);
        s.drag(560, 1.0, now); // pulled back before letting go
        assert_eq!(s.release(W, now, false), Some((1, false)));
        let mid = now + Duration::from_millis(40);
        let x = s.offset(1, mid);
        assert!(s.moving(mid) && x > 0.0 && x < 60.0);
        s.press(1, 700, mid);
        assert!(s.drag(700, 1.0, mid) && (s.offset(1, mid) - x).abs() < 0.5, "no jump");
        s.release(W, mid, false);
        let later = mid + Duration::from_secs(1);
        assert_eq!(s.place(1, frame(), later), frame());
        s.tidy(later, |_| true);
        assert!(!s.any());
    }

    #[test]
    fn without_animations_it_is_there_at_once() {
        let (now, mut s) = (Instant::now(), Swipe::default());
        s.press(1, 500, now);
        s.drag(100, 1.0, now);
        assert_eq!(s.release(W, now, true), Some((1, true)));
        assert!(s.gone(1, W, now) && !s.moving(now));
    }

    #[test]
    fn a_card_taken_away_lets_go_of_the_pointer() {
        let (now, mut s) = (Instant::now(), Swipe::default());
        s.press(1, 500, now);
        s.drag(600, 1.0, now);
        s.tidy(now, |uid| uid == 1);
        assert!(s.holding() && s.any());
        s.tidy(now, |_| false);
        assert!(!s.holding() && !s.any());
    }
}
