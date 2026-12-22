//! A short notice in the lower right corner of the main screen: what was
//! done and what it replaced, or why something could not be done. It comes
//! in, stays a moment and leaves on its own.

use std::time::{Duration, Instant};

use argentwin_core::geom::Rect;

use crate::{icons, render::paint::TextStyle, ui::Ui};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Done,
    /// Nothing is wrong, but the user should know.
    Info,
    Failed,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Notice {
    pub kind: Kind,
    pub title: String,
    /// One or two lines under the title; empty for none.
    pub body: String,
    pub at: Instant,
}

impl Notice {
    /// How long it stays: long enough to be read.
    pub fn shown(&self) -> Duration {
        match (self.kind, self.body.is_empty()) {
            (Kind::Failed, _) => Duration::from_millis(7000),
            (_, false) => Duration::from_millis(5000),
            _ => Duration::from_millis(2800),
        }
    }

    /// Whether it still shows (with a frame to spare, which clears it).
    pub fn alive(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.at) < self.shown() + Duration::from_millis(150)
    }
}

/// Draws the notice in the lower right corner of `area`, `lift` pixels over
/// its usual place (the charger's notice is under it).
pub fn draw(ui: &mut Ui, area: Rect, lift: f32, now: Instant) {
    let Some(notice) = ui.state.notice.clone() else {
        return;
    };
    let age = now.saturating_duration_since(notice.at).as_secs_f32();
    let left = notice.shown().as_secs_f32() - age;
    if left <= 0.0 {
        return;
    }
    let t = *ui.t;
    let pal = *ui.pal;
    let shown = (1.0 - (1.0 - (age / 0.28).min(1.0)).powi(3)) * (left / 0.25).min(1.0);
    let (glyph, ink) = match notice.kind {
        Kind::Done => (icons::CHECK, pal.primary),
        Kind::Info => (icons::WALLPAPER, pal.tertiary),
        Kind::Failed => (icons::ERROR, pal.error),
    };
    let title_style = TextStyle::new(t.font.normal).weight(650.0);
    let body_style = TextStyle::new(t.font.small).wrap();
    let pad = t.font.normal * 0.95;
    let dot = t.font.normal * 2.3;
    let widest = (t.font.normal * 25.0).min(area.w * 0.6);
    let (tw, _) = ui.p.measure(&notice.title, title_style);
    let (bw, _) = ui.p.measure(&notice.body, body_style);
    let text_w = tw.max(bw).min(widest) + 4.0;
    let lines = if notice.body.is_empty() {
        0.0
    } else if bw <= text_w {
        1.0
    } else {
        // Words do not fill the lines: a little more than the plain sum.
        (bw * 1.08 / text_w).ceil().clamp(1.0, 4.0)
    };
    let title_h = t.font.normal * 1.5;
    let body_h = lines * t.font.small * 1.4;
    let h = (title_h + body_h).max(dot) + pad * 2.0;
    let w = pad * 3.0 + dot + text_w;
    let margin = 18.0;
    let card = Rect::new(
        area.right() - w - margin + (1.0 - shown) * w * 0.3,
        area.bottom() - h - margin - lift,
        w,
        h,
    );
    let radius = t.rounding.large.min(h / 2.0);
    ui.p.faded(shown, |p| {
        p.glow(card, radius, pal.shadow.with_alpha(0.35), 14.0);
        p.rect(card, radius, pal.surface_container_high.fade(0.96));
        p.outline(card, radius, 1.0, ink.with_alpha(0.35));
        let (cx, cy) = (card.x + pad + dot / 2.0, card.y + h / 2.0);
        p.circle(cx, cy, dot / 2.0, ink.with_alpha(0.16));
        p.icon(glyph, cx, cy, dot * 0.6, 1.0, ink);
        let x = card.x + pad * 2.0 + dot;
        let y = card.y + (h - title_h - body_h) / 2.0;
        p.text(
            &notice.title,
            Rect::new(x, y, text_w, title_h),
            title_style,
            pal.on_surface,
        );
        if lines > 0.0 {
            p.text(
                &notice.body,
                Rect::new(x, y + title_h, text_w, body_h + 4.0),
                body_style,
                pal.on_surface_variant,
            );
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failures_stay_longer_than_plain_news() {
        let notice = |kind, body: &str| Notice {
            kind,
            title: "t".into(),
            body: body.into(),
            at: Instant::now(),
        };
        let done = notice(Kind::Done, "");
        let failed = notice(Kind::Failed, "why");
        assert!(failed.shown() > done.shown());
        assert!(done.alive(done.at));
        assert!(!done.alive(done.at + done.shown() + Duration::from_secs(1)));
    }
}
