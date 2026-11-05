//! Handoff UI/flags and original generated commodity artwork.
//! Generated-art prompts and provenance live in assets/art/manifest.json.
use bevy::prelude::*;
use std::collections::BTreeMap;
#[derive(Resource)]
pub struct Icons(pub BTreeMap<&'static str, Handle<Image>>);
impl Icons {
    pub fn get(&self, key: &str) -> Handle<Image> {
        self.0.get(key).cloned().unwrap_or_default()
    }
}
fn image(bytes: &[u8], images: &mut Assets<Image>) -> Handle<Image> {
    images.add(
        Image::from_buffer(
            bytes,
            bevy::image::ImageType::Extension("png"),
            bevy::image::CompressedImageFormats::NONE,
            true,
            bevy::image::ImageSampler::linear(),
            bevy::asset::RenderAssetUsages::default(),
        )
        .expect("embedded original UI artwork"),
    )
}
pub fn setup(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let mut entries = BTreeMap::new();
    // Original industrial-atlas goods; source prompts and hashes in assets/art/manifest.json.
    for (key, bytes) in [
        (
            "goods/food",
            include_bytes!("../../../assets/art/goods/food-v1.png").as_slice(),
        ),
        (
            "goods/tools",
            include_bytes!("../../../assets/art/goods/tools-v1.png").as_slice(),
        ),
        (
            "goods/grain",
            include_bytes!("../../../assets/art/goods/grain-v1.png").as_slice(),
        ),
        (
            "goods/iron-ore",
            include_bytes!("../../../assets/art/goods/iron-ore-v1.png").as_slice(),
        ),
        (
            "goods/steel",
            include_bytes!("../../../assets/art/goods/steel-v1.png").as_slice(),
        ),
    ] {
        entries.insert(key, image(bytes, &mut images));
    }

    entries.insert(
        "back",
        image(include_bytes!("../../../assets/ui/back.png"), &mut images),
    );
    entries.insert(
        "bell",
        image(include_bytes!("../../../assets/ui/bell.png"), &mut images),
    );
    entries.insert(
        "close",
        image(include_bytes!("../../../assets/ui/close.png"), &mut images),
    );
    entries.insert(
        "companies",
        image(
            include_bytes!("../../../assets/ui/companies.png"),
            &mut images,
        ),
    );
    entries.insert(
        "country",
        image(
            include_bytes!("../../../assets/ui/country.png"),
            &mut images,
        ),
    );
    entries.insert(
        "diplomacy",
        image(
            include_bytes!("../../../assets/ui/diplomacy.png"),
            &mut images,
        ),
    );
    entries.insert(
        "economy",
        image(
            include_bytes!("../../../assets/ui/economy.png"),
            &mut images,
        ),
    );
    entries.insert(
        "energy",
        image(include_bytes!("../../../assets/ui/energy.png"), &mut images),
    );
    entries.insert(
        "flags/albiora",
        image(
            include_bytes!("../../../assets/ui/flags/albiora.png"),
            &mut images,
        ),
    );
    entries.insert(
        "flags/amazonia",
        image(
            include_bytes!("../../../assets/ui/flags/amazonia.png"),
            &mut images,
        ),
    );
    entries.insert(
        "flags/anatolia",
        image(
            include_bytes!("../../../assets/ui/flags/anatolia.png"),
            &mut images,
        ),
    );
    entries.insert(
        "flags/andesia",
        image(
            include_bytes!("../../../assets/ui/flags/andesia.png"),
            &mut images,
        ),
    );
    entries.insert(
        "flags/angola",
        image(
            include_bytes!("../../../assets/ui/flags/angola.png"),
            &mut images,
        ),
    );
    entries.insert(
        "flags/arabia",
        image(
            include_bytes!("../../../assets/ui/flags/arabia.png"),
            &mut images,
        ),
    );
    entries.insert(
        "flags/australis",
        image(
            include_bytes!("../../../assets/ui/flags/australis.png"),
            &mut images,
        ),
    );
    entries.insert(
        "flags/azania",
        image(
            include_bytes!("../../../assets/ui/flags/azania.png"),
            &mut images,
        ),
    );
    entries.insert(
        "flags/borealia",
        image(
            include_bytes!("../../../assets/ui/flags/borealia.png"),
            &mut images,
        ),
    );
    entries.insert(
        "flags/cascadia",
        image(
            include_bytes!("../../../assets/ui/flags/cascadia.png"),
            &mut images,
        ),
    );
    entries.insert(
        "flags/congo",
        image(
            include_bytes!("../../../assets/ui/flags/congo.png"),
            &mut images,
        ),
    );
    entries.insert(
        "flags/danubria",
        image(
            include_bytes!("../../../assets/ui/flags/danubria.png"),
            &mut images,
        ),
    );
    entries.insert(
        "flags/eastasia",
        image(
            include_bytes!("../../../assets/ui/flags/eastasia.png"),
            &mut images,
        ),
    );
    entries.insert(
        "flags/hindustan",
        image(
            include_bytes!("../../../assets/ui/flags/hindustan.png"),
            &mut images,
        ),
    );
    entries.insert(
        "flags/iberonne",
        image(
            include_bytes!("../../../assets/ui/flags/iberonne.png"),
            &mut images,
        ),
    );
    entries.insert(
        "flags/kalaharia",
        image(
            include_bytes!("../../../assets/ui/flags/kalaharia.png"),
            &mut images,
        ),
    );
    entries.insert(
        "flags/laurentia",
        image(
            include_bytes!("../../../assets/ui/flags/laurentia.png"),
            &mut images,
        ),
    );
    entries.insert(
        "flags/madagascar",
        image(
            include_bytes!("../../../assets/ui/flags/madagascar.png"),
            &mut images,
        ),
    );
    entries.insert(
        "flags/maghreb",
        image(
            include_bytes!("../../../assets/ui/flags/maghreb.png"),
            &mut images,
        ),
    );
    entries.insert(
        "flags/mekong",
        image(
            include_bytes!("../../../assets/ui/flags/mekong.png"),
            &mut images,
        ),
    );
    entries.insert(
        "flags/meso_cariba",
        image(
            include_bytes!("../../../assets/ui/flags/meso_cariba.png"),
            &mut images,
        ),
    );
    entries.insert(
        "flags/moanara",
        image(
            include_bytes!("../../../assets/ui/flags/moanara.png"),
            &mut images,
        ),
    );
    entries.insert(
        "flags/nordmark",
        image(
            include_bytes!("../../../assets/ui/flags/nordmark.png"),
            &mut images,
        ),
    );
    entries.insert(
        "flags/nubia",
        image(
            include_bytes!("../../../assets/ui/flags/nubia.png"),
            &mut images,
        ),
    );
    entries.insert(
        "flags/nusantara",
        image(
            include_bytes!("../../../assets/ui/flags/nusantara.png"),
            &mut images,
        ),
    );
    entries.insert(
        "flags/pampasia",
        image(
            include_bytes!("../../../assets/ui/flags/pampasia.png"),
            &mut images,
        ),
    );
    entries.insert(
        "flags/persiara",
        image(
            include_bytes!("../../../assets/ui/flags/persiara.png"),
            &mut images,
        ),
    );
    entries.insert(
        "flags/rhenmark",
        image(
            include_bytes!("../../../assets/ui/flags/rhenmark.png"),
            &mut images,
        ),
    );
    entries.insert(
        "flags/sahelia",
        image(
            include_bytes!("../../../assets/ui/flags/sahelia.png"),
            &mut images,
        ),
    );
    entries.insert(
        "flags/siberia",
        image(
            include_bytes!("../../../assets/ui/flags/siberia.png"),
            &mut images,
        ),
    );
    entries.insert(
        "flags/swahilia",
        image(
            include_bytes!("../../../assets/ui/flags/swahilia.png"),
            &mut images,
        ),
    );
    entries.insert(
        "flags/turkestan",
        image(
            include_bytes!("../../../assets/ui/flags/turkestan.png"),
            &mut images,
        ),
    );
    entries.insert(
        "flags/zambezia",
        image(
            include_bytes!("../../../assets/ui/flags/zambezia.png"),
            &mut images,
        ),
    );
    entries.insert(
        "flags/zanzibar",
        image(
            include_bytes!("../../../assets/ui/flags/zanzibar.png"),
            &mut images,
        ),
    );
    entries.insert(
        "focus",
        image(include_bytes!("../../../assets/ui/focus.png"), &mut images),
    );
    entries.insert(
        "globe",
        image(include_bytes!("../../../assets/ui/globe.png"), &mut images),
    );
    entries.insert(
        "help",
        image(include_bytes!("../../../assets/ui/help.png"), &mut images),
    );
    entries.insert(
        "industry",
        image(
            include_bytes!("../../../assets/ui/industry.png"),
            &mut images,
        ),
    );
    entries.insert(
        "logistics",
        image(
            include_bytes!("../../../assets/ui/logistics.png"),
            &mut images,
        ),
    );
    entries.insert(
        "menu",
        image(include_bytes!("../../../assets/ui/menu.png"), &mut images),
    );
    entries.insert(
        "military",
        image(
            include_bytes!("../../../assets/ui/military.png"),
            &mut images,
        ),
    );
    entries.insert(
        "minus",
        image(include_bytes!("../../../assets/ui/minus.png"), &mut images),
    );
    entries.insert(
        "next",
        image(include_bytes!("../../../assets/ui/next.png"), &mut images),
    );
    entries.insert(
        "pause",
        image(include_bytes!("../../../assets/ui/pause.png"), &mut images),
    );
    entries.insert(
        "play",
        image(include_bytes!("../../../assets/ui/play.png"), &mut images),
    );
    entries.insert(
        "plus",
        image(include_bytes!("../../../assets/ui/plus.png"), &mut images),
    );
    entries.insert(
        "provinces",
        image(
            include_bytes!("../../../assets/ui/provinces.png"),
            &mut images,
        ),
    );
    entries.insert(
        "research",
        image(
            include_bytes!("../../../assets/ui/research.png"),
            &mut images,
        ),
    );
    entries.insert(
        "skills",
        image(include_bytes!("../../../assets/ui/skills.png"), &mut images),
    );
    entries.insert(
        "step",
        image(include_bytes!("../../../assets/ui/step.png"), &mut images),
    );
    entries.insert(
        "trade",
        image(include_bytes!("../../../assets/ui/trade.png"), &mut images),
    );
    commands.insert_resource(Icons(entries));
}
