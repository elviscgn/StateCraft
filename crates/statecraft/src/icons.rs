//! Handoff UI icons and flags, plus original catalogue artwork and portrait studies.
//! Artwork prompts, hashes and provenance live in `assets/art/manifest.json`.
use bevy::prelude::*;
use std::collections::BTreeMap;
#[derive(Resource)]
pub struct Icons(pub BTreeMap<&'static str, Handle<Image>>);
impl Icons {
    pub fn get(&self, key: &str) -> Handle<Image> {
        self.0.get(key).cloned().unwrap_or_default()
    }
    /// Only bound artwork: lets callers keep layout without drawing a blank image.
    pub fn find(&self, key: &str) -> Option<Handle<Image>> {
        self.0.get(key).cloned()
    }
}
/// Full-colour catalogue art for the goods the simulation implements, by semantic ID.
/// Further catalogue art stays in `assets/art/goods` until its good exists.
const GOOD_ART: [(&str, &[u8]); 5] = [
    (
        "art/grain",
        include_bytes!("../../../assets/art/goods/grain-v1.png"),
    ),
    (
        "art/food",
        include_bytes!("../../../assets/art/goods/food-v1.png"),
    ),
    (
        "art/iron-ore",
        include_bytes!("../../../assets/art/goods/iron-ore-v1.png"),
    ),
    (
        "art/steel",
        include_bytes!("../../../assets/art/goods/steel-v1.png"),
    ),
    (
        "art/tools",
        include_bytes!("../../../assets/art/goods/tools-v1.png"),
    ),
];
/// Fictional portrait studies keyed `portraits/<flag key>` (`meso_cariba`, not the
/// art file's `meso-cariba`). They are visual studies, not named officeholders.
const PORTRAITS: [(&str, &[u8]); 35] = [
    (
        "portraits/albiora",
        include_bytes!("../../../assets/art/portraits/albiora-v1.png"),
    ),
    (
        "portraits/amazonia",
        include_bytes!("../../../assets/art/portraits/amazonia-v1.png"),
    ),
    (
        "portraits/anatolia",
        include_bytes!("../../../assets/art/portraits/anatolia-v1.png"),
    ),
    (
        "portraits/andesia",
        include_bytes!("../../../assets/art/portraits/andesia-v1.png"),
    ),
    (
        "portraits/angola",
        include_bytes!("../../../assets/art/portraits/angola-v1.png"),
    ),
    (
        "portraits/arabia",
        include_bytes!("../../../assets/art/portraits/arabia-v1.png"),
    ),
    (
        "portraits/australis",
        include_bytes!("../../../assets/art/portraits/australis-v1.png"),
    ),
    (
        "portraits/azania",
        include_bytes!("../../../assets/art/portraits/azania-v1.png"),
    ),
    (
        "portraits/borealia",
        include_bytes!("../../../assets/art/portraits/borealia-v1.png"),
    ),
    (
        "portraits/cascadia",
        include_bytes!("../../../assets/art/portraits/cascadia-v1.png"),
    ),
    (
        "portraits/congo",
        include_bytes!("../../../assets/art/portraits/congo-v1.png"),
    ),
    (
        "portraits/danubria",
        include_bytes!("../../../assets/art/portraits/danubria-v1.png"),
    ),
    (
        "portraits/eastasia",
        include_bytes!("../../../assets/art/portraits/eastasia-v1.png"),
    ),
    (
        "portraits/hindustan",
        include_bytes!("../../../assets/art/portraits/hindustan-v1.png"),
    ),
    (
        "portraits/iberonne",
        include_bytes!("../../../assets/art/portraits/iberonne-v1.png"),
    ),
    (
        "portraits/kalaharia",
        include_bytes!("../../../assets/art/portraits/kalaharia-v1.png"),
    ),
    (
        "portraits/laurentia",
        include_bytes!("../../../assets/art/portraits/laurentia-v1.png"),
    ),
    (
        "portraits/madagascar",
        include_bytes!("../../../assets/art/portraits/madagascar-v1.png"),
    ),
    (
        "portraits/maghreb",
        include_bytes!("../../../assets/art/portraits/maghreb-v1.png"),
    ),
    (
        "portraits/mekong",
        include_bytes!("../../../assets/art/portraits/mekong-v1.png"),
    ),
    (
        "portraits/meso_cariba",
        include_bytes!("../../../assets/art/portraits/meso-cariba-v1.png"),
    ),
    (
        "portraits/moanara",
        include_bytes!("../../../assets/art/portraits/moanara-v1.png"),
    ),
    (
        "portraits/nordmark",
        include_bytes!("../../../assets/art/portraits/nordmark-v1.png"),
    ),
    (
        "portraits/nubia",
        include_bytes!("../../../assets/art/portraits/nubia-v1.png"),
    ),
    (
        "portraits/nusantara",
        include_bytes!("../../../assets/art/portraits/nusantara-v1.png"),
    ),
    (
        "portraits/pampasia",
        include_bytes!("../../../assets/art/portraits/pampasia-v1.png"),
    ),
    (
        "portraits/persiara",
        include_bytes!("../../../assets/art/portraits/persiara-v1.png"),
    ),
    (
        "portraits/rhenmark",
        include_bytes!("../../../assets/art/portraits/rhenmark-v1.png"),
    ),
    (
        "portraits/sahelia",
        include_bytes!("../../../assets/art/portraits/sahelia-v1.png"),
    ),
    (
        "portraits/siberia",
        include_bytes!("../../../assets/art/portraits/siberia-v1.png"),
    ),
    (
        "portraits/swahilia",
        include_bytes!("../../../assets/art/portraits/swahilia-v1.png"),
    ),
    (
        "portraits/turkestan",
        include_bytes!("../../../assets/art/portraits/turkestan-v1.png"),
    ),
    (
        "portraits/zambezia",
        include_bytes!("../../../assets/art/portraits/zambezia-v1.png"),
    ),
    (
        "portraits/zanzibar",
        include_bytes!("../../../assets/art/portraits/zanzibar-v1.png"),
    ),
    // Supplied by the project owner: Zanzibar's economy adviser (unnamed).
    (
        "advisers/zanzibar",
        include_bytes!("../../../assets/art/portraits/zanzibar-economy-v1.png"),
    ),
];
/// The item illustration bound to an implemented good. Bindings are explicit: the
/// legacy Food and Tools art covers only those two goods, not every processed food
/// or machine in the wider catalogue.
pub fn good_art(good: statecraft_sim::Good) -> &'static str {
    use statecraft_sim::Good;
    match good {
        Good::Grain => "art/grain",
        Good::Food => "art/food",
        Good::IronOre => "art/iron-ore",
        Good::Steel => "art/steel",
        Good::Tools => "art/tools",
    }
}
/// The portrait study for a country's flag key; absent keys draw nothing.
pub fn portrait(flag: &str) -> String {
    format!("portraits/{flag}")
}
/// The economy adviser shown to a country's leader, where one has been supplied.
pub fn adviser(flag: &str) -> String {
    format!("advisers/{flag}")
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
    // Decoded once at startup and shared by handle; never per frame.
    for (key, bytes) in GOOD_ART {
        entries.insert(key, image(bytes, &mut images));
    }
    for (key, bytes) in PORTRAITS {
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
        "rankings",
        image(
            include_bytes!("../../../assets/ui/rankings.png"),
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
