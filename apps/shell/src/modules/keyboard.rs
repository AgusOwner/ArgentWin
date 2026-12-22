//! The keyboard languages bubble, beside the bar's language indicator: the
//! layouts installed in Windows, the one in use marked; a click on another
//! changes to it. Win+Space shows it for a moment as it goes to the next.

use argentwin_core::geom::Rect;

use crate::{
    actions::Action,
    icons,
    modules::wifi::pill,
    render::paint::TextStyle,
    strings::word,
    ui::{Ctx, Ui},
};

/// At most this many rows; more layouts than that is unusual.
const MAX_ROWS: usize = 8;

fn header_height(ctx: &Ctx) -> f32 {
    ctx.t.font.normal * 2.4
}

fn row_height(ctx: &Ctx) -> f32 {
    ctx.t.font.normal * 3.4
}

fn button_height(ctx: &Ctx) -> f32 {
    ctx.t.font.normal * 2.5
}

pub fn size(ctx: &Ctx) -> (f32, f32) {
    let t = ctx.t;
    let rows = ctx.state.keyboard.layouts.len().clamp(1, MAX_ROWS) as f32;
    (
        t.bar_inner * 6.2 + t.padding.medium * 2.0,
        header_height(ctx)
            + rows * row_height(ctx)
            + t.spacing.medium
            + button_height(ctx)
            + t.padding.medium * 2.0,
    )
}

pub fn draw(ui: &mut Ui, rect: Rect) {
    let t = *ui.t;
    let pal = *ui.pal;
    let ctx = ui.ctx();
    let (header_h, row_h, button_h) = (header_height(&ctx), row_height(&ctx), button_height(&ctx));
    let area = rect.inset(t.padding.medium);
    let state = ui.state;

    ui.p.text(
        word("keyboard_title"),
        Rect::new(
            area.x + t.spacing.small,
            area.y,
            area.w - t.spacing.small,
            header_h,
        ),
        TextStyle::new(t.font.normal * 1.05).weight(700.0),
        pal.on_surface,
    );

    let mut y = area.y + header_h;
    for layout in state.keyboard.layouts.iter().take(MAX_ROWS) {
        let row = Rect::new(area.x, y, area.w, row_h - 3.0);
        let radius = t.rounding.medium;
        let on = layout.handle == state.keyboard.current;
        if on {
            ui.p.rect(row, radius, pal.primary.with_alpha(0.16));
        }
        ui.button(
            row,
            radius,
            pal.on_surface,
            Action::SetKeyboard(layout.handle),
        );
        // Its letters, as the bar shows them.
        let side = row.h * 0.7;
        let badge = Rect::new(
            row.x + (row.h - side) / 2.0,
            row.y + (row.h - side) / 2.0,
            side,
            side,
        );
        ui.p.rect(
            badge,
            side * 0.3,
            if on {
                pal.primary
            } else {
                pal.on_surface.with_alpha(0.08)
            },
        );
        ui.p.text(
            &layout.code,
            badge,
            TextStyle::new(t.font.small * 0.95).weight(700.0).center(),
            if on { pal.on_primary } else { pal.on_surface },
        );
        let check = t.icon.small;
        let x = badge.right() + t.spacing.medium;
        let w = row.right() - x - check - t.spacing.medium;
        ui.p.text(
            &layout.language,
            Rect::new(x, row.y + row.h * 0.12, w, row.h * 0.42),
            TextStyle::new(t.font.smaller).weight(650.0),
            pal.on_surface,
        );
        ui.p.text(
            &layout.name,
            Rect::new(x, row.y + row.h * 0.5, w, row.h * 0.38),
            TextStyle::new(t.font.small),
            pal.on_surface_variant,
        );
        if on {
            ui.p.icon(
                icons::CHECK,
                row.right() - check / 2.0 - t.spacing.small,
                row.center().1,
                check,
                1.0,
                pal.primary,
            );
        }
        y += row_h;
    }

    let button = Rect::new(area.x, area.bottom() - button_h, area.w, button_h);
    pill(
        ui,
        button,
        word("keyboard_settings"),
        true,
        Action::OpenKeyboardSettings,
    );
}
