//! Fit the existing world camera, not the tiles or the screen-space UI.
use bevy::{prelude::*, window::PrimaryWindow};

use super::{TILE_PX, hud::HudRoot, tiles::MAP_Y_OFFSET};
use crate::game::GRID_SIZE;

const BOARD: f32 = GRID_SIZE as f32 * TILE_PX;
const SIDE: f32 = 16.;
const BOTTOM: f32 = 32.;

#[derive(Debug, PartialEq)]
struct Frame {
    world_per_pixel: f32,
    camera_y: f32,
}

impl Frame {
    fn fit(size: Vec2, hud_bottom: f32) -> Option<Self> {
        let top = 64_f32.max(hud_bottom + 8.);
        let side = BOARD.min(size.x - 2. * SIDE).min(size.y - top - BOTTOM);
        if !size.is_finite() || !hud_bottom.is_finite() || side < 1. {
            return None; // Minimized, or no room left: retain the last valid projection.
        }
        let world_per_pixel = BOARD / side;
        // World Y points up. Center the board between the HUD and the bottom inset.
        let camera_y = MAP_Y_OFFSET + (top - BOTTOM) * 0.5 * world_per_pixel;
        Some(Self {
            world_per_pixel,
            camera_y,
        })
    }
}

pub(super) fn fit_camera(
    windows: Query<&Window, With<PrimaryWindow>>,
    hud: Query<(&ComputedNode, &UiGlobalTransform), With<HudRoot>>,
    mut cameras: Query<(&mut Projection, &mut Transform), With<Camera2d>>,
) {
    let (Ok(window), Ok((projection, transform))) = (windows.single(), cameras.single_mut()) else {
        return;
    };
    // Update uses the last settled UI layout. Only the persistent top HUD counts;
    // the handbook and other modal panels deliberately cover the board.
    let hud_bottom = hud.single().map_or(0., |(node, global)| {
        (global.translation.y + node.size().y * 0.5) / window.scale_factor()
    });
    let Some(frame) = Frame::fit(window.resolution.size(), hud_bottom) else {
        return;
    };
    if let Some(mut scale) = projection.filter_map_unchanged(|p| match p {
        Projection::Orthographic(ortho) => Some(&mut ortho.scale),
        _ => None,
    }) {
        scale.set_if_neq(frame.world_per_pixel);
        transform
            .map_unchanged(|t| &mut t.translation.y)
            .set_if_neq(frame.camera_y);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::window::WindowResolution;

    fn bounds(size: Vec2, frame: Frame) -> Rect {
        let center = 0.5 * size + Vec2::Y * (frame.camera_y - MAP_Y_OFFSET) / frame.world_per_pixel;
        Rect::from_center_size(center, Vec2::splat(BOARD / frame.world_per_pixel))
    }

    #[test]
    fn board_fits_wide_short_narrow_and_wrapped_hud() {
        let default = Frame::fit(Vec2::splat(800.), 50.).unwrap();
        assert_eq!(
            default,
            Frame {
                world_per_pixel: 1.,
                camera_y: 0.
            }
        );
        assert_eq!(
            bounds(Vec2::splat(800.), default),
            Rect::new(48., 64., 752., 768.)
        );
        for (size, bottom, expected_side) in [
            (Vec2::new(1280., 720.), 50., 624.),
            (Vec2::new(480., 960.), 50., 448.),
            (Vec2::new(640., 480.), 50., 384.),
            (Vec2::new(480., 360.), 102., 218.),
            (Vec2::new(1920., 1080.), 102., 704.),
        ] {
            let rect = bounds(size, Frame::fit(size, bottom).unwrap());
            assert!((rect.width() - expected_side).abs() < 0.001);
            assert!((rect.height() - expected_side).abs() < 0.001);
            assert!(rect.min.x >= SIDE && rect.max.x <= size.x - SIDE);
            assert!(rect.min.y >= bottom + 8. - 0.001 && rect.max.y <= size.y - BOTTOM + 0.001);
        }
        for size in [Vec2::ZERO, Vec2::splat(1.), Vec2::NAN] {
            assert!(Frame::fit(size, 40.).is_none());
        }
    }

    #[test]
    fn camera_fits_same_logical_layout_at_both_display_scales_ignoring_other_panels() {
        for dpi in [1., 2.] {
            let mut app = App::new();
            app.add_systems(Update, fit_camera);
            let camera = app.world_mut().spawn(Camera2d).id();
            app.world_mut().spawn((
                PrimaryWindow,
                Window {
                    resolution: WindowResolution::new((480. * dpi) as u32, (360. * dpi) as u32)
                        .with_scale_factor_override(dpi),
                    ..default()
                },
            ));
            app.world_mut().spawn((
                HudRoot,
                ComputedNode {
                    size: Vec2::new(464., 64.) * dpi,
                    ..default()
                },
                UiGlobalTransform::from_xy(240. * dpi, 40. * dpi),
            ));
            app.world_mut().spawn((
                ComputedNode {
                    size: Vec2::splat(240.) * dpi,
                    ..default()
                },
                UiGlobalTransform::from_xy(240. * dpi, 180. * dpi),
            ));
            app.update();
            let Projection::Orthographic(ortho) = app.world().get::<Projection>(camera).unwrap()
            else {
                panic!("expected the existing 2D camera")
            };
            let rect = bounds(
                Vec2::new(480., 360.),
                Frame {
                    world_per_pixel: ortho.scale,
                    camera_y: app.world().get::<Transform>(camera).unwrap().translation.y,
                },
            );
            assert!((rect.min.y - 80.).abs() < 0.001);
            assert!((rect.max.y - 328.).abs() < 0.001);
            assert!(
                app.world()
                    .get::<Camera>(camera)
                    .unwrap()
                    .viewport
                    .is_none()
            );
        }
    }
}
