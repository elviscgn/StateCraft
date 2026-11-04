//! Small shared Kenney vocabulary. No runtime file or network dependency.
use bevy::prelude::*;
#[derive(Clone)]
pub struct Model {
    pub parts: Vec<(Handle<Mesh>, Handle<StandardMaterial>)>,
}
impl Model {
    pub fn spawn(&self, parent: &mut ChildSpawnerCommands, transform: Transform) {
        parent
            .spawn((transform, Visibility::default()))
            .with_children(|root| {
                for (mesh, material) in &self.parts {
                    root.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(material.clone())));
                }
            });
    }
}
#[derive(Resource)]
pub struct Models {
    pub entries: Vec<(&'static str, Model)>,
}
impl Models {
    pub fn get(&self, key: &str) -> &Model {
        &self
            .entries
            .iter()
            .find(|e| e.0 == key)
            .expect("registered Kenney model")
            .1
    }
}

const EXTRA: &[(&str, &str, &[u8])] = &[
    (
        "road-straight",
        "roads/road-straight.glb",
        include_bytes!("../../../assets/kenney/roads/road-straight.glb"),
    ),
    (
        "road-crossroad",
        "roads/road-crossroad.glb",
        include_bytes!("../../../assets/kenney/roads/road-crossroad.glb"),
    ),
    (
        "road-intersection",
        "roads/road-intersection.glb",
        include_bytes!("../../../assets/kenney/roads/road-intersection.glb"),
    ),
    (
        "road-bend",
        "roads/road-bend.glb",
        include_bytes!("../../../assets/kenney/roads/road-bend.glb"),
    ),
    (
        "road-end",
        "roads/road-end.glb",
        include_bytes!("../../../assets/kenney/roads/road-end.glb"),
    ),
    (
        "road-crossing",
        "roads/road-crossing.glb",
        include_bytes!("../../../assets/kenney/roads/road-crossing.glb"),
    ),
    (
        "light-curved",
        "roads/light-curved.glb",
        include_bytes!("../../../assets/kenney/roads/light-curved.glb"),
    ),
    (
        "road-sign-stop",
        "roads/road-sign-stop.glb",
        include_bytes!("../../../assets/kenney/roads/road-sign-stop.glb"),
    ),
    (
        "urban-building-d",
        "commercial/building-d.glb",
        include_bytes!("../../../assets/kenney/commercial/building-d.glb"),
    ),
    (
        "urban-building-f",
        "commercial/building-f.glb",
        include_bytes!("../../../assets/kenney/commercial/building-f.glb"),
    ),
    (
        "urban-building-h",
        "commercial/building-h.glb",
        include_bytes!("../../../assets/kenney/commercial/building-h.glb"),
    ),
    (
        "urban-building-j",
        "commercial/building-j.glb",
        include_bytes!("../../../assets/kenney/commercial/building-j.glb"),
    ),
    (
        "urban-building-l",
        "commercial/building-l.glb",
        include_bytes!("../../../assets/kenney/commercial/building-l.glb"),
    ),
    (
        "urban-building-n",
        "commercial/building-n.glb",
        include_bytes!("../../../assets/kenney/commercial/building-n.glb"),
    ),
    (
        "urban-building-skyscraper-a",
        "commercial/building-skyscraper-a.glb",
        include_bytes!("../../../assets/kenney/commercial/building-skyscraper-a.glb"),
    ),
    (
        "urban-building-skyscraper-c",
        "commercial/building-skyscraper-c.glb",
        include_bytes!("../../../assets/kenney/commercial/building-skyscraper-c.glb"),
    ),
];

pub fn register(app: &mut App) {
    let registry = app
        .world_mut()
        .resource_mut::<bevy::asset::io::embedded::EmbeddedAssetRegistry>();
    registry.insert_asset(
        std::path::PathBuf::new(),
        std::path::Path::new("statecraft/kenney/Textures/colormap.png"),
        include_bytes!("../../../assets/kenney/Textures/colormap.png"),
    );
    registry.insert_asset(
        std::path::PathBuf::new(),
        std::path::Path::new("statecraft/kenney/factory.glb"),
        include_bytes!("../../../assets/kenney/factory.glb"),
    );
    registry.insert_asset(
        std::path::PathBuf::new(),
        std::path::Path::new("statecraft/kenney/industrial/Textures/colormap.png"),
        include_bytes!("../../../assets/kenney/industrial/Textures/colormap.png"),
    );
    registry.insert_asset(
        std::path::PathBuf::new(),
        std::path::Path::new("statecraft/kenney/industrial/building-a.glb"),
        include_bytes!("../../../assets/kenney/industrial/building-a.glb"),
    );
    registry.insert_asset(
        std::path::PathBuf::new(),
        std::path::Path::new("statecraft/kenney/industrial/building-b.glb"),
        include_bytes!("../../../assets/kenney/industrial/building-b.glb"),
    );
    registry.insert_asset(
        std::path::PathBuf::new(),
        std::path::Path::new("statecraft/kenney/industrial/building-c.glb"),
        include_bytes!("../../../assets/kenney/industrial/building-c.glb"),
    );
    registry.insert_asset(
        std::path::PathBuf::new(),
        std::path::Path::new("statecraft/kenney/industrial/building-d.glb"),
        include_bytes!("../../../assets/kenney/industrial/building-d.glb"),
    );
    registry.insert_asset(
        std::path::PathBuf::new(),
        std::path::Path::new("statecraft/kenney/industrial/windmill.glb"),
        include_bytes!("../../../assets/kenney/industrial/windmill.glb"),
    );
    registry.insert_asset(
        std::path::PathBuf::new(),
        std::path::Path::new("statecraft/kenney/nature/crops_wheatStageB.glb"),
        include_bytes!("../../../assets/kenney/nature/crops_wheatStageB.glb"),
    );
    registry.insert_asset(
        std::path::PathBuf::new(),
        std::path::Path::new("statecraft/kenney/nature/rock_largeA.glb"),
        include_bytes!("../../../assets/kenney/nature/rock_largeA.glb"),
    );
    registry.insert_asset(
        std::path::PathBuf::new(),
        std::path::Path::new("statecraft/kenney/nature/tree_oak.glb"),
        include_bytes!("../../../assets/kenney/nature/tree_oak.glb"),
    );
    registry.insert_asset(
        std::path::PathBuf::new(),
        std::path::Path::new("statecraft/kenney/nature/tree_palm.glb"),
        include_bytes!("../../../assets/kenney/nature/tree_palm.glb"),
    );
    registry.insert_asset(
        std::path::PathBuf::new(),
        std::path::Path::new("statecraft/kenney/suburban/Textures/colormap.png"),
        include_bytes!("../../../assets/kenney/suburban/Textures/colormap.png"),
    );
    registry.insert_asset(
        std::path::PathBuf::new(),
        std::path::Path::new("statecraft/kenney/suburban/building-type-a.glb"),
        include_bytes!("../../../assets/kenney/suburban/building-type-a.glb"),
    );
    registry.insert_asset(
        std::path::PathBuf::new(),
        std::path::Path::new("statecraft/kenney/suburban/building-type-b.glb"),
        include_bytes!("../../../assets/kenney/suburban/building-type-b.glb"),
    );
    registry.insert_asset(
        std::path::PathBuf::new(),
        std::path::Path::new("statecraft/kenney/suburban/building-type-f.glb"),
        include_bytes!("../../../assets/kenney/suburban/building-type-f.glb"),
    );
    registry.insert_asset(
        std::path::PathBuf::new(),
        std::path::Path::new("statecraft/kenney/suburban/building-type-c.glb"),
        include_bytes!("../../../assets/kenney/suburban/building-type-c.glb"),
    );
    registry.insert_asset(
        std::path::PathBuf::new(),
        std::path::Path::new("statecraft/kenney/suburban/building-type-d.glb"),
        include_bytes!("../../../assets/kenney/suburban/building-type-d.glb"),
    );
    registry.insert_asset(
        std::path::PathBuf::new(),
        std::path::Path::new("statecraft/kenney/suburban/building-type-e.glb"),
        include_bytes!("../../../assets/kenney/suburban/building-type-e.glb"),
    );
    registry.insert_asset(
        std::path::PathBuf::new(),
        std::path::Path::new("statecraft/kenney/suburban/building-type-g.glb"),
        include_bytes!("../../../assets/kenney/suburban/building-type-g.glb"),
    );
    registry.insert_asset(
        std::path::PathBuf::new(),
        std::path::Path::new("statecraft/kenney/suburban/building-type-h.glb"),
        include_bytes!("../../../assets/kenney/suburban/building-type-h.glb"),
    );
    registry.insert_asset(
        std::path::PathBuf::new(),
        std::path::Path::new("statecraft/kenney/suburban/building-type-i.glb"),
        include_bytes!("../../../assets/kenney/suburban/building-type-i.glb"),
    );
    registry.insert_asset(
        std::path::PathBuf::new(),
        std::path::Path::new("statecraft/kenney/suburban/building-type-k.glb"),
        include_bytes!("../../../assets/kenney/suburban/building-type-k.glb"),
    );
    registry.insert_asset(
        std::path::PathBuf::new(),
        std::path::Path::new("statecraft/kenney/suburban/building-type-m.glb"),
        include_bytes!("../../../assets/kenney/suburban/building-type-m.glb"),
    );
    registry.insert_asset(
        std::path::PathBuf::new(),
        std::path::Path::new("statecraft/kenney/commercial/building-a.glb"),
        include_bytes!("../../../assets/kenney/commercial/building-a.glb"),
    );
    registry.insert_asset(
        std::path::PathBuf::new(),
        std::path::Path::new("statecraft/kenney/commercial/building-b.glb"),
        include_bytes!("../../../assets/kenney/commercial/building-b.glb"),
    );
    registry.insert_asset(
        std::path::PathBuf::new(),
        std::path::Path::new("statecraft/kenney/commercial/building-c.glb"),
        include_bytes!("../../../assets/kenney/commercial/building-c.glb"),
    );
    registry.insert_asset(
        std::path::PathBuf::new(),
        std::path::Path::new("statecraft/kenney/industrial/water-tower.glb"),
        include_bytes!("../../../assets/kenney/industrial/water-tower.glb"),
    );
    registry.insert_asset(
        std::path::PathBuf::new(),
        std::path::Path::new("statecraft/kenney/commercial/Textures/colormap.png"),
        include_bytes!("../../../assets/kenney/commercial/Textures/colormap.png"),
    );
    registry.insert_asset(
        std::path::PathBuf::new(),
        std::path::Path::new("statecraft/kenney/roads/Textures/colormap.png"),
        include_bytes!("../../../assets/kenney/roads/Textures/colormap.png"),
    );
    for (_, file, bytes) in EXTRA {
        registry.insert_asset(
            std::path::PathBuf::new(),
            std::path::Path::new(&format!("statecraft/kenney/{file}")),
            *bytes,
        );
    }
}
pub fn setup(mut commands: Commands, server: Res<AssetServer>) {
    let mut entries = vec![
(
        "house-a",
        Model {
            parts: vec![(
                server.load(
                    "embedded://statecraft/kenney/suburban/building-type-a.glb#Mesh0/Primitive0",
                ),
                server.load(
                    "embedded://statecraft/kenney/suburban/building-type-a.glb#Material0/std",
                ),
            )],
        },
    ),
(
        "house-b",
        Model {
            parts: vec![(
                server.load(
                    "embedded://statecraft/kenney/suburban/building-type-b.glb#Mesh0/Primitive0",
                ),
                server.load(
                    "embedded://statecraft/kenney/suburban/building-type-b.glb#Material0/std",
                ),
            )],
        },
    ),
(
        "house-c",
        Model {
            parts: vec![(
                server.load(
                    "embedded://statecraft/kenney/suburban/building-type-f.glb#Mesh0/Primitive0",
                ),
                server.load(
                    "embedded://statecraft/kenney/suburban/building-type-f.glb#Material0/std",
                ),
            )],
        },
    ),
(
        "factory",
        Model {
            parts: vec![
                (
                    server.load(
                        "embedded://statecraft/kenney/industrial/building-a.glb#Mesh0/Primitive0",
                    ),
                    server.load(
                        "embedded://statecraft/kenney/industrial/building-a.glb#Material0/std",
                    ),
                ),
                (
                    server.load(
                        "embedded://statecraft/kenney/industrial/building-a.glb#Mesh0/Primitive1",
                    ),
                    server.load(
                        "embedded://statecraft/kenney/industrial/building-a.glb#Material1/std",
                    ),
                ),
            ],
        },
    ),
(
        "food-works",
        Model {
            parts: vec![
                (
                    server.load(
                        "embedded://statecraft/kenney/industrial/building-b.glb#Mesh0/Primitive0",
                    ),
                    server.load(
                        "embedded://statecraft/kenney/industrial/building-b.glb#Material0/std",
                    ),
                ),
                (
                    server.load(
                        "embedded://statecraft/kenney/industrial/building-b.glb#Mesh0/Primitive1",
                    ),
                    server.load(
                        "embedded://statecraft/kenney/industrial/building-b.glb#Material1/std",
                    ),
                ),
            ],
        },
    ),
(
        "steel-works",
        Model {
            parts: vec![
                (
                    server.load(
                        "embedded://statecraft/kenney/industrial/building-c.glb#Mesh0/Primitive0",
                    ),
                    server.load(
                        "embedded://statecraft/kenney/industrial/building-c.glb#Material0/std",
                    ),
                ),
                (
                    server.load(
                        "embedded://statecraft/kenney/industrial/building-c.glb#Mesh0/Primitive1",
                    ),
                    server.load(
                        "embedded://statecraft/kenney/industrial/building-c.glb#Material1/std",
                    ),
                ),
            ],
        },
    ),
(
        "tools-works",
        Model {
            parts: vec![
                (
                    server.load(
                        "embedded://statecraft/kenney/industrial/building-d.glb#Mesh0/Primitive0",
                    ),
                    server.load(
                        "embedded://statecraft/kenney/industrial/building-d.glb#Material0/std",
                    ),
                ),
                (
                    server.load(
                        "embedded://statecraft/kenney/industrial/building-d.glb#Mesh0/Primitive1",
                    ),
                    server.load(
                        "embedded://statecraft/kenney/industrial/building-d.glb#Material1/std",
                    ),
                ),
            ],
        },
    ),
(
        "power",
        Model {
            parts: vec![(
                server
                    .load("embedded://statecraft/kenney/industrial/windmill.glb#Mesh0/Primitive0"),
                server.load("embedded://statecraft/kenney/industrial/windmill.glb#Material0/std"),
            )],
        },
    ),
(
        "oak",
        Model {
            parts: vec![
                (
                    server
                        .load("embedded://statecraft/kenney/nature/tree_oak.glb#Mesh0/Primitive0"),
                    server.load("embedded://statecraft/kenney/nature/tree_oak.glb#Material0/std"),
                ),
                (
                    server
                        .load("embedded://statecraft/kenney/nature/tree_oak.glb#Mesh0/Primitive1"),
                    server.load("embedded://statecraft/kenney/nature/tree_oak.glb#Material1/std"),
                ),
            ],
        },
    ),
(
        "palm",
        Model {
            parts: vec![
                (
                    server
                        .load("embedded://statecraft/kenney/nature/tree_palm.glb#Mesh0/Primitive0"),
                    server.load("embedded://statecraft/kenney/nature/tree_palm.glb#Material0/std"),
                ),
                (
                    server
                        .load("embedded://statecraft/kenney/nature/tree_palm.glb#Mesh0/Primitive1"),
                    server.load("embedded://statecraft/kenney/nature/tree_palm.glb#Material1/std"),
                ),
            ],
        },
    ),
("wheat",Model {parts:vec![
        (server.load("embedded://statecraft/kenney/nature/crops_wheatStageB.glb#Mesh0/Primitive0"),server.load("embedded://statecraft/kenney/nature/crops_wheatStageB.glb#Material0/std")),
        (server.load("embedded://statecraft/kenney/nature/crops_wheatStageB.glb#Mesh0/Primitive1"),server.load("embedded://statecraft/kenney/nature/crops_wheatStageB.glb#Material1/std")),
    ]}),
(
        "rock",
        Model {
            parts: vec![
                (
                    server.load(
                        "embedded://statecraft/kenney/nature/rock_largeA.glb#Mesh0/Primitive0",
                    ),
                    server
                        .load("embedded://statecraft/kenney/nature/rock_largeA.glb#Material0/std"),
                ),
                (
                    server.load(
                        "embedded://statecraft/kenney/nature/rock_largeA.glb#Mesh0/Primitive1",
                    ),
                    server
                        .load("embedded://statecraft/kenney/nature/rock_largeA.glb#Material1/std"),
                ),
            ],
        },
    ),
    ];
    let single = |dir: &str, file: &str| Model {
        parts: vec![(
            server.load(format!(
                "embedded://statecraft/kenney/{dir}/{file}.glb#Mesh0/Primitive0"
            )),
            server.load(format!(
                "embedded://statecraft/kenney/{dir}/{file}.glb#Material0/std"
            )),
        )],
    };
    entries.extend([
        ("house-d", single("suburban", "building-type-c")),
        ("house-e", single("suburban", "building-type-d")),
        ("house-f", single("suburban", "building-type-e")),
        ("house-g", single("suburban", "building-type-g")),
        ("house-h", single("suburban", "building-type-h")),
        ("house-i", single("suburban", "building-type-i")),
        ("house-j", single("suburban", "building-type-k")),
        ("house-k", single("suburban", "building-type-m")),
        ("shop-a", single("commercial", "building-a")),
        ("shop-b", single("commercial", "building-b")),
        ("shop-c", single("commercial", "building-c")),
        ("water-tower", single("industrial", "water-tower")),
    ]);
    for (key, file, _) in EXTRA {
        entries.push((
            key,
            Model {
                parts: vec![(
                    server.load(format!(
                        "embedded://statecraft/kenney/{file}#Mesh0/Primitive0"
                    )),
                    server.load(format!("embedded://statecraft/kenney/{file}#Material0/std")),
                )],
            },
        ));
    }
    commands.insert_resource(Models { entries });
}
