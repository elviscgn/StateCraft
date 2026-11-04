//! Shared pointer ownership and measured UI hit regions. Map and workspace gestures
//! consume the same logical pixels, including on Retina displays.
use bevy::prelude::*;

#[derive(Component, Clone, Copy)]
pub enum PointerRegion {
    Overlay,
    Workspace,
}

#[derive(Resource, Default)]
pub struct Regions {
    pub blocks: Vec<Rect>,
    pub workspace: Option<Rect>,
}
impl Regions {
    pub fn covers(&self, p: Vec2) -> bool {
        self.blocks.iter().any(|r| r.contains(p))
    }
    pub fn overlaps(&self, rect: Rect) -> bool {
        self.blocks.iter().any(|r| {
            r.min.x < rect.max.x
                && r.max.x > rect.min.x
                && r.min.y < rect.max.y
                && r.max.y > rect.min.y
        })
    }
}
pub fn collect(
    mut regions: ResMut<Regions>,
    nodes: Query<(
        &PointerRegion,
        &ComputedNode,
        &UiGlobalTransform,
        &InheritedVisibility,
    )>,
) {
    regions.blocks.clear();
    regions.workspace = None;
    for (kind, node, transform, visibility) in &nodes {
        let size = node.size() * node.inverse_scale_factor();
        if !visibility.get() || size.min_element() <= 0. {
            continue;
        }
        let centre = transform.affine().translation * node.inverse_scale_factor();
        let rect = Rect::from_center_size(centre, size);
        if matches!(kind, PointerRegion::Workspace) {
            regions.workspace = Some(rect);
        }
        regions.blocks.push(rect);
    }
}

#[derive(Resource, Default)]
pub struct MapPointer {
    pub click: Option<Vec2>,
    pub double: bool,
}

#[derive(Default)]
pub struct Gesture {
    start: Option<Vec2>,
    last: Option<Vec2>,
    dragging: bool,
    last_click: Option<(f64, Vec2)>,
}
impl Gesture {
    /// Returns a logical drag delta; a release only clicks when the same map-owned
    /// press stayed within the drag threshold. Pressing a panel can never grab land.
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        pointer: Option<Vec2>,
        down: bool,
        pressed: bool,
        released: bool,
        allowed: bool,
        now: f64,
        output: &mut MapPointer,
    ) -> Vec2 {
        output.click = None;
        output.double = false;
        if pressed {
            self.start = pointer.filter(|_| allowed);
            self.last = self.start;
            self.dragging = false;
        }
        let mut delta = Vec2::ZERO;
        if down && let (Some(start), Some(last), Some(at)) = (self.start, self.last, pointer) {
            if self.dragging || start.distance(at) > 4. {
                self.dragging = true;
                delta = at - last;
            }
            self.last = Some(at);
        }
        if released {
            if self.start.is_some()
                && !self.dragging
                && allowed
                && let Some(at) = pointer
            {
                output.click = Some(at);
                output.double = self
                    .last_click
                    .is_some_and(|(t, p)| now - t < 0.32 && p.distance(at) < 6.);
                self.last_click = if output.double { None } else { Some((now, at)) };
            }
            self.start = None;
            self.last = None;
            self.dragging = false;
        }
        delta
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_panel_press_cannot_become_a_map_click_or_drag() {
        let mut gesture = Gesture::default();
        let mut output = MapPointer::default();
        let p = Some(Vec2::new(300., 200.));
        gesture.update(p, true, true, false, false, 0., &mut output);
        assert_eq!(
            gesture.update(
                Some(Vec2::new(900., 200.)),
                true,
                false,
                false,
                true,
                0.1,
                &mut output
            ),
            Vec2::ZERO
        );
        gesture.update(p, false, false, true, true, 0.2, &mut output);
        assert_eq!(output.click, None);
    }
    #[test]
    fn dragging_does_not_place_on_release_and_clicks_are_not_reused() {
        let mut gesture = Gesture::default();
        let mut output = MapPointer::default();
        gesture.update(Some(Vec2::ZERO), true, true, false, true, 0., &mut output);
        assert_eq!(
            gesture.update(
                Some(Vec2::new(30., 20.)),
                true,
                false,
                false,
                true,
                0.1,
                &mut output
            ),
            Vec2::new(30., 20.)
        );
        gesture.update(
            Some(Vec2::new(30., 20.)),
            false,
            false,
            true,
            true,
            0.2,
            &mut output,
        );
        assert_eq!(output.click, None);
        for (t, double) in [(1., false), (1.2, true)] {
            gesture.update(Some(Vec2::ZERO), true, true, false, true, t, &mut output);
            gesture.update(
                Some(Vec2::ZERO),
                false,
                false,
                true,
                true,
                t + 0.01,
                &mut output,
            );
            assert_eq!(output.click, Some(Vec2::ZERO));
            assert_eq!(output.double, double);
        }
    }
}
