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
}
pub fn setup(mut commands: Commands, server: Res<AssetServer>) {
    let entries = vec![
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
    commands.insert_resource(Models { entries });
}
