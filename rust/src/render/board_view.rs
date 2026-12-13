//! One layout in effective UI pixels for both the persistent HUD and the existing world camera.
use super::{TILE_PX, tiles::MAP_Y_OFFSET};
use crate::game::GRID_SIZE;
use bevy::{prelude::*, ui::UiScale, window::PrimaryWindow};
const WORLD: f32 = GRID_SIZE as f32 * TILE_PX;

#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub(crate) struct Frame {
    pub size: Vec2,
    scale: f32,
    pub compact: bool,
    pub large: bool,
    pub panes: [Rect; 2],
    pub rail: Rect,
    pub board: Rect,
    pub footer: Rect,
}
impl Default for Frame {
    fn default() -> Self {
        Self::fit(Vec2::splat(800.), 1.).unwrap()
    }
}

// Budget real wrapped copy in the same coordinate space as the field and developer badge.
// The first row shares the speaker and controls. The remaining rows belong to the body.
#[derive(Clone, Copy)]
pub(super) struct DialogueMetrics {
    pub font: f32,
    pub leading: f32,
    rows: u8,
}
impl DialogueMetrics {
    fn at(width: f32) -> Self {
        let (font, leading, rows) = if width >= 700. {
            (16., 18., 3)
        } else if width >= 440. {
            (13.5, 15., 4)
        } else {
            (12., 13., if width < 300. { 6 } else { 5 })
        };
        Self {
            font,
            leading,
            rows,
        }
    }
    fn reserve(self) -> f32 {
        self.leading * f32::from(self.rows) + 6.
    }
}
impl Frame {
    pub(super) fn dialogue_metrics(self) -> DialogueMetrics {
        DialogueMetrics::at(self.footer.width())
    }
    pub(super) fn fit(logical: Vec2, scale: f32) -> Option<Self> {
        let size = logical / scale;
        if !size.is_finite() || !scale.is_finite() || scale <= 0. {
            return None;
        }
        let compact = size.x < 448. || size.y < 356.;
        let large = size.x >= 680. && size.y >= 540.;
        let tiny = size.y < 260. || size.x < 300.;
        let inset = if tiny { 3. } else { 8. };
        let gap = if tiny { 2. } else { 8. };
        let rail_w = if compact {
            0.
        } else {
            (size.x * 0.27).clamp(148., 210.)
        };
        let right = size.x - inset - rail_w - if compact { 0. } else { gap };
        let pane_w = ((right - inset - gap) * 0.5).floor();
        let vertical = if large { inset } else { 3. };
        let pane_h = if tiny {
            24.
        } else if large {
            68.
        } else {
            34.
        };
        let panes = [
            Rect::new(inset, vertical, inset + pane_w, vertical + pane_h),
            Rect::new(inset + pane_w + gap, vertical, right, vertical + pane_h),
        ];
        let badge = if cfg!(feature = "dev-tools") {
            if tiny { 10. } else { 16. }
        } else {
            0.
        };
        // Keep this reservation fixed across scene changes; only the content switches.
        let foot_h = if tiny {
            31.
        } else {
            (DialogueMetrics::at(right - inset).reserve() + badge).max(if large {
                64.
            } else {
                44.
            })
        };
        let footer = Rect::new(
            inset,
            size.y - vertical - foot_h,
            right,
            size.y - vertical - badge,
        );
        let board_gap = if large { gap } else { 2. };
        let play = Rect::new(
            inset,
            panes[0].max.y + board_gap,
            right,
            footer.min.y - board_gap,
        );
        // Rect normalizes a reversed dimension. Refuse a minimized window *before* fitting.
        if footer.min.y - board_gap <= panes[0].max.y + board_gap || pane_w < 1. {
            return None;
        }
        let side = play.size().min_element().min(WORLD);
        Some(Self {
            size,
            scale,
            compact,
            large,
            panes,
            footer,
            rail: Rect::new(
                size.x - inset - rail_w,
                inset,
                size.x - inset,
                size.y - inset,
            ),
            board: Rect::from_center_size(play.center(), Vec2::splat(side)),
        })
    }
    fn camera(self) -> (f32, Vec2) {
        let world_per_ui = WORLD / self.board.width();
        let shift = (self.board.center() - self.size * 0.5) * world_per_ui;
        (
            world_per_ui / self.scale,
            Vec2::new(-shift.x, MAP_Y_OFFSET + shift.y),
        )
    }
    pub(super) fn tiny(&self) -> bool {
        self.panes[0].height() < 30.
    }
}
pub(super) fn measure(
    windows: Query<&Window, With<PrimaryWindow>>,
    scale: Option<Res<UiScale>>,
    mut frame: ResMut<Frame>,
) {
    if let Ok(w) = windows.single()
        && let Some(new) = Frame::fit(w.size(), scale.map_or(1., |s| s.0))
    {
        frame.set_if_neq(new);
    }
}
pub(super) fn fit_camera(
    frame: Res<Frame>,
    mut cameras: Query<(&mut Projection, &mut Transform), With<Camera2d>>,
) {
    if let Ok((projection, mut transform)) = cameras.single_mut()
        && let Some(mut old_scale) = projection.filter_map_unchanged(|p| match p {
            Projection::Orthographic(o) => Some(&mut o.scale),
            _ => None,
        })
    {
        let (s, center) = frame.camera();
        old_scale.set_if_neq(s);
        let z = transform.translation.z;
        transform
            .reborrow()
            .map_unchanged(|t| &mut t.translation)
            .set_if_neq(center.extend(z));
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_dpi_is_applied_by_window_and_ui_scale_only_once() {
        use bevy::window::WindowResolution;
        let mut app = App::new();
        app.init_resource::<Frame>()
            .insert_resource(UiScale(1.25))
            .add_systems(Update, measure);
        let id = app
            .world_mut()
            .spawn((Window::default(), PrimaryWindow))
            .id();
        for dpi in [1., 1.25, 2.] {
            let logical = Vec2::new(600., 450.);
            let physical = (logical * dpi).as_uvec2();
            app.world_mut().get_mut::<Window>(id).unwrap().resolution =
                WindowResolution::new(physical.x, physical.y).with_scale_factor_override(dpi);
            app.update();
            let measured = *app.world().resource::<Frame>();
            // A fractional DPI may round the physical height down by half a pixel.
            assert_eq!(
                measured,
                Frame::fit(physical.as_vec2() / dpi, 1.25).unwrap()
            );
            assert!(measured.size.distance(Vec2::new(480., 360.)) < 1.);
            assert!(!measured.compact);
        }
    }
    #[test]
    fn one_grid_fits_every_bucket_independently_of_gear_or_strike() {
        for (w, h, compact) in [
            (960, 880, false),
            (800, 800, false),
            (480, 360, false),
            (448, 356, false),
            (447, 356, true),
            (448, 355, true),
            (180, 120, true),
            (180, 800, true),
            (800, 120, true),
            (1920, 1080, false),
        ] {
            let size = Vec2::new(w as f32, h as f32);
            for scale in [1., 1.25, 2.] {
                let f = Frame::fit(size * scale, scale).unwrap();
                assert_eq!(f.compact, compact);
                assert_eq!(f.board.width(), f.board.height());
                assert!(f.board.min.y >= f.panes[0].max.y && f.board.max.y <= f.footer.min.y);
                assert!(f.board.min.x >= f.panes[0].min.x && f.board.max.x <= f.panes[1].max.x);
                if !compact {
                    assert!(f.panes[1].max.x < f.rail.min.x);
                }
                match (w, h) {
                    (960, 880) => assert_eq!(f.board.width(), WORLD),
                    (800, 800) => assert_eq!(f.board.width(), 566.),
                    (480, 360) => assert_eq!(
                        f.board.width(),
                        if cfg!(feature = "dev-tools") {
                            229.
                        } else {
                            245.
                        }
                    ),
                    (180, 120) => assert!(f.board.width() >= 55.),
                    _ => {}
                }
                let (s, c) = f.camera();
                let project = |p: Vec2| size * 0.5 + (p - c) * Vec2::new(1., -1.) / (scale * s);
                assert!(
                    project(Vec2::new(-WORLD * 0.5, MAP_Y_OFFSET + WORLD * 0.5))
                        .distance(f.board.min)
                        < 0.001
                );
                assert!(
                    project(Vec2::new(WORLD * 0.5, MAP_Y_OFFSET - WORLD * 0.5))
                        .distance(f.board.max)
                        < 0.001
                );
            }
        }
        assert!(Frame::fit(Vec2::ZERO, 1.).is_none());
        assert!(Frame::fit(Vec2::NAN, 1.).is_none());
        assert!(Frame::fit(Vec2::splat(480.), 0.).is_none());
    }
}
