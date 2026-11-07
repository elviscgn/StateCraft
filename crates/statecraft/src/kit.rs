//! Wider Kenney vocabulary for settlements, industry, resource sites and bases.
//!
//! Models are unchanged CC0 Kenney files (see `assets/kenney-kit/models.json`), embedded
//! so there is no runtime file or network access. Multi-part models (vehicles, trains)
//! keep each node's local transform, read from the glTF node table at startup.
use bevy::prelude::*;

const FILES: &[(&str, &[u8])] = &[
    (
        "train/train-carriage-box.glb",
        include_bytes!("../../../assets/kenney-kit/train/train-carriage-box.glb"),
    ),
    (
        "train/train-carriage-lumber.glb",
        include_bytes!("../../../assets/kenney-kit/train/train-carriage-lumber.glb"),
    ),
    (
        "train/train-carriage-flatbed.glb",
        include_bytes!("../../../assets/kenney-kit/train/train-carriage-flatbed.glb"),
    ),
    (
        "train/train-carriage-flatbed-wood.glb",
        include_bytes!("../../../assets/kenney-kit/train/train-carriage-flatbed-wood.glb"),
    ),
    (
        "train/train-carriage-wood.glb",
        include_bytes!("../../../assets/kenney-kit/train/train-carriage-wood.glb"),
    ),
    (
        "train/train-carriage-tank-large.glb",
        include_bytes!("../../../assets/kenney-kit/train/train-carriage-tank-large.glb"),
    ),
    (
        "train/train-carriage-container-green.glb",
        include_bytes!("../../../assets/kenney-kit/train/train-carriage-container-green.glb"),
    ),
    (
        "train/train-diesel-b.glb",
        include_bytes!("../../../assets/kenney-kit/train/train-diesel-b.glb"),
    ),
    (
        "train/train-diesel-c.glb",
        include_bytes!("../../../assets/kenney-kit/train/train-diesel-c.glb"),
    ),
    (
        "train/train-diesel-box-a.glb",
        include_bytes!("../../../assets/kenney-kit/train/train-diesel-box-a.glb"),
    ),
    (
        "train/train-diesel-box-b.glb",
        include_bytes!("../../../assets/kenney-kit/train/train-diesel-box-b.glb"),
    ),
    (
        "train/train-diesel-box-c.glb",
        include_bytes!("../../../assets/kenney-kit/train/train-diesel-box-c.glb"),
    ),
    (
        "train/train-locomotive-b.glb",
        include_bytes!("../../../assets/kenney-kit/train/train-locomotive-b.glb"),
    ),
    (
        "train/train-locomotive-c.glb",
        include_bytes!("../../../assets/kenney-kit/train/train-locomotive-c.glb"),
    ),
    (
        "train/train-locomotive-passenger-a.glb",
        include_bytes!("../../../assets/kenney-kit/train/train-locomotive-passenger-a.glb"),
    ),
    (
        "train/train-locomotive-passenger-b.glb",
        include_bytes!("../../../assets/kenney-kit/train/train-locomotive-passenger-b.glb"),
    ),
    (
        "train/train-electric-bullet-a.glb",
        include_bytes!("../../../assets/kenney-kit/train/train-electric-bullet-a.glb"),
    ),
    (
        "train/train-electric-bullet-b.glb",
        include_bytes!("../../../assets/kenney-kit/train/train-electric-bullet-b.glb"),
    ),
    (
        "train/train-electric-bullet-c.glb",
        include_bytes!("../../../assets/kenney-kit/train/train-electric-bullet-c.glb"),
    ),
    (
        "train/train-electric-city-a.glb",
        include_bytes!("../../../assets/kenney-kit/train/train-electric-city-a.glb"),
    ),
    (
        "train/train-electric-city-b.glb",
        include_bytes!("../../../assets/kenney-kit/train/train-electric-city-b.glb"),
    ),
    (
        "train/train-electric-city-c.glb",
        include_bytes!("../../../assets/kenney-kit/train/train-electric-city-c.glb"),
    ),
    (
        "train/train-electric-double-a.glb",
        include_bytes!("../../../assets/kenney-kit/train/train-electric-double-a.glb"),
    ),
    (
        "train/train-electric-double-b.glb",
        include_bytes!("../../../assets/kenney-kit/train/train-electric-double-b.glb"),
    ),
    (
        "train/train-electric-double-c.glb",
        include_bytes!("../../../assets/kenney-kit/train/train-electric-double-c.glb"),
    ),
    (
        "train/train-electric-subway-a.glb",
        include_bytes!("../../../assets/kenney-kit/train/train-electric-subway-a.glb"),
    ),
    (
        "train/train-electric-subway-b.glb",
        include_bytes!("../../../assets/kenney-kit/train/train-electric-subway-b.glb"),
    ),
    (
        "train/train-electric-subway-c.glb",
        include_bytes!("../../../assets/kenney-kit/train/train-electric-subway-c.glb"),
    ),
    (
        "train/train-tram-classic.glb",
        include_bytes!("../../../assets/kenney-kit/train/train-tram-classic.glb"),
    ),
    (
        "train/train-tram-modern.glb",
        include_bytes!("../../../assets/kenney-kit/train/train-tram-modern.glb"),
    ),
    (
        "train/train-tram-round.glb",
        include_bytes!("../../../assets/kenney-kit/train/train-tram-round.glb"),
    ),
    (
        "train/railroad-rail-straight.glb",
        include_bytes!("../../../assets/kenney-kit/train/railroad-rail-straight.glb"),
    ),
    (
        "car/ambulance.glb",
        include_bytes!("../../../assets/kenney-kit/car/ambulance.glb"),
    ),
    (
        "car/firetruck.glb",
        include_bytes!("../../../assets/kenney-kit/car/firetruck.glb"),
    ),
    (
        "car/police.glb",
        include_bytes!("../../../assets/kenney-kit/car/police.glb"),
    ),
    (
        "car/taxi.glb",
        include_bytes!("../../../assets/kenney-kit/car/taxi.glb"),
    ),
    (
        "car/sedan-sports.glb",
        include_bytes!("../../../assets/kenney-kit/car/sedan-sports.glb"),
    ),
    (
        "car/suv-luxury.glb",
        include_bytes!("../../../assets/kenney-kit/car/suv-luxury.glb"),
    ),
    (
        "car/hatchback-sports.glb",
        include_bytes!("../../../assets/kenney-kit/car/hatchback-sports.glb"),
    ),
    (
        "car/delivery-flat.glb",
        include_bytes!("../../../assets/kenney-kit/car/delivery-flat.glb"),
    ),
    (
        "car/cone.glb",
        include_bytes!("../../../assets/kenney-kit/car/cone.glb"),
    ),
    (
        "car/box.glb",
        include_bytes!("../../../assets/kenney-kit/car/box.glb"),
    ),
    (
        "commercial/detail-awning.glb",
        include_bytes!("../../../assets/kenney-kit/commercial/detail-awning.glb"),
    ),
    (
        "commercial/detail-awning-wide.glb",
        include_bytes!("../../../assets/kenney-kit/commercial/detail-awning-wide.glb"),
    ),
    (
        "commercial/detail-parasol-a.glb",
        include_bytes!("../../../assets/kenney-kit/commercial/detail-parasol-a.glb"),
    ),
    (
        "commercial/detail-parasol-b.glb",
        include_bytes!("../../../assets/kenney-kit/commercial/detail-parasol-b.glb"),
    ),
    (
        "commercial/detail-overhang.glb",
        include_bytes!("../../../assets/kenney-kit/commercial/detail-overhang.glb"),
    ),
    (
        "suburban/fence-1x3.glb",
        include_bytes!("../../../assets/kenney-kit/suburban/fence-1x3.glb"),
    ),
    (
        "suburban/fence-low.glb",
        include_bytes!("../../../assets/kenney-kit/suburban/fence-low.glb"),
    ),
    (
        "suburban/planter.glb",
        include_bytes!("../../../assets/kenney-kit/suburban/planter.glb"),
    ),
    (
        "suburban/path-stones-short.glb",
        include_bytes!("../../../assets/kenney-kit/suburban/path-stones-short.glb"),
    ),
    (
        "suburban/driveway-long.glb",
        include_bytes!("../../../assets/kenney-kit/suburban/driveway-long.glb"),
    ),
    (
        "industrial/chimney-basic.glb",
        include_bytes!("../../../assets/kenney-kit/industrial/chimney-basic.glb"),
    ),
    (
        "industrial/solar-panel-portrait-group.glb",
        include_bytes!("../../../assets/kenney-kit/industrial/solar-panel-portrait-group.glb"),
    ),
    (
        "suburban/building-type-a.glb",
        include_bytes!("../../../assets/kenney/suburban/building-type-a.glb"),
    ),
    (
        "suburban/building-type-b.glb",
        include_bytes!("../../../assets/kenney/suburban/building-type-b.glb"),
    ),
    (
        "suburban/building-type-c.glb",
        include_bytes!("../../../assets/kenney/suburban/building-type-c.glb"),
    ),
    (
        "suburban/building-type-d.glb",
        include_bytes!("../../../assets/kenney/suburban/building-type-d.glb"),
    ),
    (
        "suburban/building-type-e.glb",
        include_bytes!("../../../assets/kenney/suburban/building-type-e.glb"),
    ),
    (
        "suburban/building-type-f.glb",
        include_bytes!("../../../assets/kenney/suburban/building-type-f.glb"),
    ),
    (
        "suburban/building-type-g.glb",
        include_bytes!("../../../assets/kenney/suburban/building-type-g.glb"),
    ),
    (
        "suburban/building-type-h.glb",
        include_bytes!("../../../assets/kenney/suburban/building-type-h.glb"),
    ),
    (
        "suburban/building-type-i.glb",
        include_bytes!("../../../assets/kenney/suburban/building-type-i.glb"),
    ),
    (
        "suburban/building-type-k.glb",
        include_bytes!("../../../assets/kenney/suburban/building-type-k.glb"),
    ),
    (
        "suburban/building-type-m.glb",
        include_bytes!("../../../assets/kenney/suburban/building-type-m.glb"),
    ),
    (
        "commercial/building-e.glb",
        include_bytes!("../../../assets/kenney-kit/commercial/building-e.glb"),
    ),
    (
        "commercial/building-g.glb",
        include_bytes!("../../../assets/kenney-kit/commercial/building-g.glb"),
    ),
    (
        "commercial/building-i.glb",
        include_bytes!("../../../assets/kenney-kit/commercial/building-i.glb"),
    ),
    (
        "commercial/building-k.glb",
        include_bytes!("../../../assets/kenney-kit/commercial/building-k.glb"),
    ),
    (
        "commercial/building-m.glb",
        include_bytes!("../../../assets/kenney-kit/commercial/building-m.glb"),
    ),
    (
        "commercial/building-skyscraper-b.glb",
        include_bytes!("../../../assets/kenney-kit/commercial/building-skyscraper-b.glb"),
    ),
    (
        "commercial/building-skyscraper-d.glb",
        include_bytes!("../../../assets/kenney-kit/commercial/building-skyscraper-d.glb"),
    ),
    (
        "commercial/building-skyscraper-e.glb",
        include_bytes!("../../../assets/kenney-kit/commercial/building-skyscraper-e.glb"),
    ),
    (
        "commercial/low-detail-building-a.glb",
        include_bytes!("../../../assets/kenney-kit/commercial/low-detail-building-a.glb"),
    ),
    (
        "commercial/low-detail-building-b.glb",
        include_bytes!("../../../assets/kenney-kit/commercial/low-detail-building-b.glb"),
    ),
    (
        "commercial/low-detail-building-c.glb",
        include_bytes!("../../../assets/kenney-kit/commercial/low-detail-building-c.glb"),
    ),
    (
        "commercial/low-detail-building-d.glb",
        include_bytes!("../../../assets/kenney-kit/commercial/low-detail-building-d.glb"),
    ),
    (
        "commercial/low-detail-building-e.glb",
        include_bytes!("../../../assets/kenney-kit/commercial/low-detail-building-e.glb"),
    ),
    (
        "commercial/low-detail-building-f.glb",
        include_bytes!("../../../assets/kenney-kit/commercial/low-detail-building-f.glb"),
    ),
    (
        "commercial/low-detail-building-g.glb",
        include_bytes!("../../../assets/kenney-kit/commercial/low-detail-building-g.glb"),
    ),
    (
        "commercial/low-detail-building-h.glb",
        include_bytes!("../../../assets/kenney-kit/commercial/low-detail-building-h.glb"),
    ),
    (
        "commercial/low-detail-building-i.glb",
        include_bytes!("../../../assets/kenney-kit/commercial/low-detail-building-i.glb"),
    ),
    (
        "commercial/low-detail-building-j.glb",
        include_bytes!("../../../assets/kenney-kit/commercial/low-detail-building-j.glb"),
    ),
    (
        "commercial/low-detail-building-k.glb",
        include_bytes!("../../../assets/kenney-kit/commercial/low-detail-building-k.glb"),
    ),
    (
        "commercial/low-detail-building-l.glb",
        include_bytes!("../../../assets/kenney-kit/commercial/low-detail-building-l.glb"),
    ),
    (
        "commercial/low-detail-building-m.glb",
        include_bytes!("../../../assets/kenney-kit/commercial/low-detail-building-m.glb"),
    ),
    (
        "commercial/low-detail-building-n.glb",
        include_bytes!("../../../assets/kenney-kit/commercial/low-detail-building-n.glb"),
    ),
    (
        "commercial/low-detail-building-wide-a.glb",
        include_bytes!("../../../assets/kenney-kit/commercial/low-detail-building-wide-a.glb"),
    ),
    (
        "commercial/low-detail-building-wide-b.glb",
        include_bytes!("../../../assets/kenney-kit/commercial/low-detail-building-wide-b.glb"),
    ),
    (
        "suburban/building-type-j.glb",
        include_bytes!("../../../assets/kenney-kit/suburban/building-type-j.glb"),
    ),
    (
        "suburban/building-type-l.glb",
        include_bytes!("../../../assets/kenney-kit/suburban/building-type-l.glb"),
    ),
    (
        "suburban/building-type-n.glb",
        include_bytes!("../../../assets/kenney-kit/suburban/building-type-n.glb"),
    ),
    (
        "suburban/building-type-o.glb",
        include_bytes!("../../../assets/kenney-kit/suburban/building-type-o.glb"),
    ),
    (
        "suburban/building-type-p.glb",
        include_bytes!("../../../assets/kenney-kit/suburban/building-type-p.glb"),
    ),
    (
        "suburban/building-type-q.glb",
        include_bytes!("../../../assets/kenney-kit/suburban/building-type-q.glb"),
    ),
    (
        "suburban/building-type-r.glb",
        include_bytes!("../../../assets/kenney-kit/suburban/building-type-r.glb"),
    ),
    (
        "suburban/building-type-s.glb",
        include_bytes!("../../../assets/kenney-kit/suburban/building-type-s.glb"),
    ),
    (
        "suburban/building-type-t.glb",
        include_bytes!("../../../assets/kenney-kit/suburban/building-type-t.glb"),
    ),
    (
        "suburban/building-type-u.glb",
        include_bytes!("../../../assets/kenney-kit/suburban/building-type-u.glb"),
    ),
    (
        "suburban/tree-large.glb",
        include_bytes!("../../../assets/kenney-kit/suburban/tree-large.glb"),
    ),
    (
        "suburban/tree-small.glb",
        include_bytes!("../../../assets/kenney-kit/suburban/tree-small.glb"),
    ),
    (
        "suburban/fence-2x3.glb",
        include_bytes!("../../../assets/kenney-kit/suburban/fence-2x3.glb"),
    ),
    (
        "suburban/driveway-short.glb",
        include_bytes!("../../../assets/kenney-kit/suburban/driveway-short.glb"),
    ),
    (
        "industrial/building-e.glb",
        include_bytes!("../../../assets/kenney-kit/industrial/building-e.glb"),
    ),
    (
        "industrial/building-f.glb",
        include_bytes!("../../../assets/kenney-kit/industrial/building-f.glb"),
    ),
    (
        "industrial/building-g.glb",
        include_bytes!("../../../assets/kenney-kit/industrial/building-g.glb"),
    ),
    (
        "industrial/building-h.glb",
        include_bytes!("../../../assets/kenney-kit/industrial/building-h.glb"),
    ),
    (
        "industrial/building-i.glb",
        include_bytes!("../../../assets/kenney-kit/industrial/building-i.glb"),
    ),
    (
        "industrial/building-j.glb",
        include_bytes!("../../../assets/kenney-kit/industrial/building-j.glb"),
    ),
    (
        "industrial/building-k.glb",
        include_bytes!("../../../assets/kenney-kit/industrial/building-k.glb"),
    ),
    (
        "industrial/building-l.glb",
        include_bytes!("../../../assets/kenney-kit/industrial/building-l.glb"),
    ),
    (
        "industrial/building-m.glb",
        include_bytes!("../../../assets/kenney-kit/industrial/building-m.glb"),
    ),
    (
        "industrial/building-n.glb",
        include_bytes!("../../../assets/kenney-kit/industrial/building-n.glb"),
    ),
    (
        "industrial/building-o.glb",
        include_bytes!("../../../assets/kenney-kit/industrial/building-o.glb"),
    ),
    (
        "industrial/building-p.glb",
        include_bytes!("../../../assets/kenney-kit/industrial/building-p.glb"),
    ),
    (
        "industrial/building-q.glb",
        include_bytes!("../../../assets/kenney-kit/industrial/building-q.glb"),
    ),
    (
        "industrial/building-r.glb",
        include_bytes!("../../../assets/kenney-kit/industrial/building-r.glb"),
    ),
    (
        "industrial/building-s.glb",
        include_bytes!("../../../assets/kenney-kit/industrial/building-s.glb"),
    ),
    (
        "industrial/building-t.glb",
        include_bytes!("../../../assets/kenney-kit/industrial/building-t.glb"),
    ),
    (
        "industrial/chimney-large.glb",
        include_bytes!("../../../assets/kenney-kit/industrial/chimney-large.glb"),
    ),
    (
        "industrial/chimney-medium.glb",
        include_bytes!("../../../assets/kenney-kit/industrial/chimney-medium.glb"),
    ),
    (
        "industrial/chimney-small.glb",
        include_bytes!("../../../assets/kenney-kit/industrial/chimney-small.glb"),
    ),
    (
        "industrial/detail-tank.glb",
        include_bytes!("../../../assets/kenney-kit/industrial/detail-tank.glb"),
    ),
    (
        "industrial/detail-tank-large.glb",
        include_bytes!("../../../assets/kenney-kit/industrial/detail-tank-large.glb"),
    ),
    (
        "industrial/shipping-container-a.glb",
        include_bytes!("../../../assets/kenney-kit/industrial/shipping-container-a.glb"),
    ),
    (
        "industrial/shipping-container-b.glb",
        include_bytes!("../../../assets/kenney-kit/industrial/shipping-container-b.glb"),
    ),
    (
        "industrial/shipping-container-c.glb",
        include_bytes!("../../../assets/kenney-kit/industrial/shipping-container-c.glb"),
    ),
    (
        "industrial/solar-panel-landscape-group.glb",
        include_bytes!("../../../assets/kenney-kit/industrial/solar-panel-landscape-group.glb"),
    ),
    (
        "industrial/windmill-low.glb",
        include_bytes!("../../../assets/kenney-kit/industrial/windmill-low.glb"),
    ),
    (
        "car/truck.glb",
        include_bytes!("../../../assets/kenney-kit/car/truck.glb"),
    ),
    (
        "car/truck-flat.glb",
        include_bytes!("../../../assets/kenney-kit/car/truck-flat.glb"),
    ),
    (
        "car/tractor.glb",
        include_bytes!("../../../assets/kenney-kit/car/tractor.glb"),
    ),
    (
        "car/tractor-shovel.glb",
        include_bytes!("../../../assets/kenney-kit/car/tractor-shovel.glb"),
    ),
    (
        "car/sedan.glb",
        include_bytes!("../../../assets/kenney-kit/car/sedan.glb"),
    ),
    (
        "car/suv.glb",
        include_bytes!("../../../assets/kenney-kit/car/suv.glb"),
    ),
    (
        "car/van.glb",
        include_bytes!("../../../assets/kenney-kit/car/van.glb"),
    ),
    (
        "car/delivery.glb",
        include_bytes!("../../../assets/kenney-kit/car/delivery.glb"),
    ),
    (
        "car/garbage-truck.glb",
        include_bytes!("../../../assets/kenney-kit/car/garbage-truck.glb"),
    ),
    (
        "train/train-carriage-coal.glb",
        include_bytes!("../../../assets/kenney-kit/train/train-carriage-coal.glb"),
    ),
    (
        "train/train-carriage-tank.glb",
        include_bytes!("../../../assets/kenney-kit/train/train-carriage-tank.glb"),
    ),
    (
        "train/train-carriage-container-red.glb",
        include_bytes!("../../../assets/kenney-kit/train/train-carriage-container-red.glb"),
    ),
    (
        "train/train-carriage-container-blue.glb",
        include_bytes!("../../../assets/kenney-kit/train/train-carriage-container-blue.glb"),
    ),
    (
        "train/train-carriage-dirt.glb",
        include_bytes!("../../../assets/kenney-kit/train/train-carriage-dirt.glb"),
    ),
    (
        "train/train-diesel-a.glb",
        include_bytes!("../../../assets/kenney-kit/train/train-diesel-a.glb"),
    ),
    (
        "train/train-locomotive-a.glb",
        include_bytes!("../../../assets/kenney-kit/train/train-locomotive-a.glb"),
    ),
    (
        "train/railroad-straight.glb",
        include_bytes!("../../../assets/kenney-kit/train/railroad-straight.glb"),
    ),
    (
        "watercraft/ship-cargo-a.glb",
        include_bytes!("../../../assets/kenney-kit/watercraft/ship-cargo-a.glb"),
    ),
    (
        "watercraft/ship-cargo-b.glb",
        include_bytes!("../../../assets/kenney-kit/watercraft/ship-cargo-b.glb"),
    ),
    (
        "watercraft/ship-cargo-c.glb",
        include_bytes!("../../../assets/kenney-kit/watercraft/ship-cargo-c.glb"),
    ),
    (
        "watercraft/ship-large.glb",
        include_bytes!("../../../assets/kenney-kit/watercraft/ship-large.glb"),
    ),
    (
        "watercraft/boat-tug-a.glb",
        include_bytes!("../../../assets/kenney-kit/watercraft/boat-tug-a.glb"),
    ),
    (
        "watercraft/boat-tug-b.glb",
        include_bytes!("../../../assets/kenney-kit/watercraft/boat-tug-b.glb"),
    ),
    (
        "watercraft/boat-fishing-small.glb",
        include_bytes!("../../../assets/kenney-kit/watercraft/boat-fishing-small.glb"),
    ),
    (
        "watercraft/cargo-pile-a.glb",
        include_bytes!("../../../assets/kenney-kit/watercraft/cargo-pile-a.glb"),
    ),
    (
        "watercraft/cargo-pile-b.glb",
        include_bytes!("../../../assets/kenney-kit/watercraft/cargo-pile-b.glb"),
    ),
    (
        "watercraft/buoy.glb",
        include_bytes!("../../../assets/kenney-kit/watercraft/buoy.glb"),
    ),
];
/// Roof colour variants of the suburban palette (see `models.json`, "derived").
pub const ROOFS: [&str; 5] = ["terracotta", "clay", "slate", "brown", "sand"];
const ROOF_TEXTURES: [&[u8]; 5] = [
    include_bytes!("../../../assets/kenney-kit/suburban/Textures/colormap-terracotta.png"),
    include_bytes!("../../../assets/kenney-kit/suburban/Textures/colormap-clay.png"),
    include_bytes!("../../../assets/kenney-kit/suburban/Textures/colormap-slate.png"),
    include_bytes!("../../../assets/kenney-kit/suburban/Textures/colormap-brown.png"),
    include_bytes!("../../../assets/kenney-kit/suburban/Textures/colormap-sand.png"),
];
const TEXTURES: &[(&str, &[u8])] = &[
    (
        "watercraft/Textures/colormap.png",
        include_bytes!("../../../assets/kenney-kit/watercraft/Textures/colormap.png"),
    ),
    (
        "car/Textures/colormap.png",
        include_bytes!("../../../assets/kenney-kit/car/Textures/colormap.png"),
    ),
    (
        "commercial/Textures/colormap.png",
        include_bytes!("../../../assets/kenney-kit/commercial/Textures/colormap.png"),
    ),
    (
        "industrial/Textures/colormap.png",
        include_bytes!("../../../assets/kenney-kit/industrial/Textures/colormap.png"),
    ),
    (
        "suburban/Textures/colormap.png",
        include_bytes!("../../../assets/kenney-kit/suburban/Textures/colormap.png"),
    ),
    (
        "train/Textures/colormap.png",
        include_bytes!("../../../assets/kenney-kit/train/Textures/colormap.png"),
    ),
];

#[derive(Clone)]
pub struct Part {
    pub mesh: Handle<Mesh>,
    pub material: Handle<StandardMaterial>,
    pub local: Transform,
}
#[derive(Clone)]
pub struct KitModel {
    pub parts: Vec<Part>,
}
impl KitModel {
    pub fn spawn(&self, parent: &mut ChildSpawnerCommands, transform: Transform) {
        parent
            .spawn((transform, Visibility::default()))
            .with_children(|root| {
                for part in &self.parts {
                    root.spawn((
                        Mesh3d(part.mesh.clone()),
                        MeshMaterial3d(part.material.clone()),
                        part.local,
                    ));
                }
            });
    }
}

/// Models keyed `pack/name`, for example `industrial/chimney-large`.
#[derive(Resource, Default)]
pub struct Kit {
    pub models: std::collections::BTreeMap<&'static str, KitModel>,
}
impl Kit {
    pub fn get(&self, key: &str) -> &KitModel {
        self.models
            .get(key)
            .unwrap_or_else(|| panic!("registered kit model {key}"))
    }
}

pub fn register(app: &mut App) {
    let mut registry = app
        .world_mut()
        .resource_mut::<bevy::asset::io::embedded::EmbeddedAssetRegistry>();
    // Each roof variant is the same house files in a sibling folder whose palette is
    // recoloured, so the glTF loader builds its materials exactly like the originals.
    for (name, bytes) in ROOFS.iter().zip(ROOF_TEXTURES) {
        registry.insert_asset(
            std::path::PathBuf::new(),
            std::path::Path::new(&format!(
                "statecraft/kit/suburban-{name}/Textures/colormap.png"
            )),
            bytes,
        );
        for (path, glb) in FILES.iter().filter(|(p, _)| p.starts_with("suburban/")) {
            let file = path.trim_start_matches("suburban/");
            registry.insert_asset(
                std::path::PathBuf::new(),
                std::path::Path::new(&format!("statecraft/kit/suburban-{name}/{file}")),
                *glb,
            );
        }
    }
    for (path, bytes) in FILES.iter().chain(TEXTURES) {
        registry.insert_asset(
            std::path::PathBuf::new(),
            std::path::Path::new(&format!("statecraft/kit/{path}")),
            *bytes,
        );
    }
    let _ = &mut registry;
}

/// The JSON chunk of a binary glTF.
fn gltf_json(bytes: &[u8]) -> serde_json::Value {
    let len = u32::from_le_bytes(bytes[12..16].try_into().expect("glb header")) as usize;
    serde_json::from_slice(&bytes[20..20 + len]).expect("embedded glTF JSON")
}
fn node_transform(node: &serde_json::Value) -> Transform {
    let f = |key: &str, n: usize, default: &[f32]| -> Vec<f32> {
        node.get(key)
            .and_then(|v| v.as_array())
            .map(|a| a.iter().map(|x| x.as_f64().unwrap_or(0.) as f32).collect())
            .filter(|v: &Vec<f32>| v.len() == n)
            .unwrap_or_else(|| default.to_vec())
    };
    let t = f("translation", 3, &[0., 0., 0.]);
    let r = f("rotation", 4, &[0., 0., 0., 1.]);
    let s = f("scale", 3, &[1., 1., 1.]);
    Transform {
        translation: Vec3::new(t[0], t[1], t[2]),
        rotation: Quat::from_xyzw(r[0], r[1], r[2], r[3]),
        scale: Vec3::new(s[0], s[1], s[2]),
    }
}

/// Every embedded model's key (`pack/name`), as `Kit::get` takes it.
#[cfg(test)]
pub fn keys() -> impl Iterator<Item = &'static str> {
    FILES.iter().filter_map(|(p, _)| p.strip_suffix(".glb"))
}

pub fn setup(mut commands: Commands, server: Res<AssetServer>) {
    let mut kit = Kit::default();
    let variants = ROOFS.iter().flat_map(|name| {
        FILES
            .iter()
            .filter(|(p, _)| p.starts_with("suburban/"))
            .map(move |(p, b)| {
                let path: &'static str = Box::leak(
                    p.replacen("suburban/", &format!("suburban-{name}/"), 1)
                        .into_boxed_str(),
                );
                (path, *b)
            })
    });
    for (path, bytes) in FILES.iter().copied().chain(variants) {
        let json = gltf_json(bytes);
        let nodes = json["nodes"].as_array().cloned().unwrap_or_default();
        let meshes = json["meshes"].as_array().cloned().unwrap_or_default();
        let mut parts = Vec::new();
        // Walk the scene graph so nested nodes compose their parents' transforms.
        let roots: Vec<usize> = json["scenes"][0]["nodes"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_u64())
                    .map(|v| v as usize)
                    .collect()
            })
            .unwrap_or_default();
        let mut stack: Vec<(usize, Transform)> = roots
            .into_iter()
            .map(|n| (n, Transform::IDENTITY))
            .collect();
        while let Some((n, parent)) = stack.pop() {
            let node = &nodes[n];
            let local = parent * node_transform(node);
            if let Some(m) = node["mesh"].as_u64() {
                let primitives = meshes[m as usize]["primitives"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default();
                for (p, primitive) in primitives.iter().enumerate() {
                    let material = primitive["material"].as_u64().unwrap_or(0);
                    parts.push(Part {
                        mesh: server.load(format!(
                            "embedded://statecraft/kit/{path}#Mesh{m}/Primitive{p}"
                        )),
                        material: server.load(format!(
                            "embedded://statecraft/kit/{path}#Material{material}/std"
                        )),
                        local,
                    });
                }
            }
            for child in node["children"].as_array().into_iter().flatten() {
                if let Some(c) = child.as_u64() {
                    stack.push((c as usize, local));
                }
            }
        }
        let key: &'static str = path.trim_end_matches(".glb");
        kit.models.insert(key, KitModel { parts });
    }
    commands.insert_resource(kit);
}
