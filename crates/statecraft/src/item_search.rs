//! Shared, presentation-only item filtering with Bevy's editable text widget.
use crate::{
    navigation::{Navigation, Screen},
    runtime::Action,
    ui::*,
};
use bevy::{input_focus::InputFocus, prelude::*, text::EditableText, ui_widgets::TextInput};
use statecraft_sim::Good;
#[derive(Resource, Default, Clone)]
pub struct Search {
    pub query: String,
    pub active: bool,
    pub block_shortcuts: bool,
    pub clear: bool,
}
#[derive(Component)]
#[require(bevy::input_focus::tab_navigation::TabIndex(0))]
pub struct SearchField;
pub fn matches(good: Good, query: &str) -> bool {
    let haystack =
        format!("{} {} {}", good.name(), good.id(), good.category().name()).to_lowercase();
    query
        .split_whitespace()
        .all(|word| haystack.contains(&word.to_lowercase()))
}
pub fn bar(parent: &mut ChildSpawnerCommands, query: &str) {
    label(parent, "Search items by name or category", 12., MUTED);
    parent
        .spawn(Node {
            width: percent(100),
            column_gap: px(8),
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|row| {
            let mut text = EditableText::new(query);
            text.max_characters = Some(80);
            row.spawn((
                SearchField,
                TextInput,
                text,
                TextFont {
                    font_size: bevy::text::FontSize::Px(14.),
                    ..default()
                },
                TextColor(INK),
                Node {
                    flex_grow: 1.,
                    min_width: px(0),
                    height: px(36),
                    padding: UiRect::axes(px(10), px(6)),
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(4)),
                    overflow: Overflow::clip(),
                    ..default()
                },
                BackgroundColor(CARD),
                BorderColor::all(LINE),
            ));
            control(
                row,
                "Clear",
                Action::ClearItemSearch,
                Val::Auto,
                Style::Button,
                None,
                None,
            );
        });
    if !query.trim().is_empty() {
        label(
            parent,
            format!(
                "{} matching items",
                Good::ALL.into_iter().filter(|g| matches(*g, query)).count()
            ),
            12.,
            MUTED,
        );
    }
}
pub fn sync(
    mut search: ResMut<Search>,
    nav: Res<Navigation>,
    mut focus: ResMut<InputFocus>,
    brand: Option<Res<crate::branding::BrandState>>,
    mut fields: Query<(Entity, &mut EditableText), With<SearchField>>,
) {
    let visible = matches!(
        (nav.screen, nav.tab),
        (Some(Screen::Country), 4) | (Some(Screen::Economy | Screen::Trade | Screen::Companies), 2)
    ) && !nav.peek
        && !brand.as_ref().is_some_and(|b| b.open);
    if !visible && fields.iter().any(|(e, _)| focus.get() == Some(e)) {
        focus.clear();
    }
    if search.clear
        && visible
        && let Some((entity, _)) = fields.iter().next()
    {
        focus.set(entity, bevy::input_focus::FocusCause::Navigated);
    }
    let was_active = search.active;
    search.active = visible && fields.iter().any(|(e, _)| focus.get() == Some(e));
    search.block_shortcuts = search.active || was_active;
    for (entity, mut text) in &mut fields {
        if search.clear {
            text.editor_mut().set_text("");
            text.queue_edit(bevy::text::TextEdit::TextEnd(false));
        } else if visible && focus.get() == Some(entity) {
            let value = text.value().to_string();
            if search.query != value {
                search.query = value;
            }
        }
    }
    if search.clear {
        search.query.clear();
        search.clear = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::retained_ui::RetainedUi;
    #[test]
    fn filters_match_names_categories_and_multiple_words() {
        assert!(matches(Good::Furniture, "FURN"));
        assert!(matches(Good::IronOre, "iron ore"));
        assert!(!matches(Good::Furniture, "steel"));
        assert!(Good::ALL.into_iter().all(|g| matches(g, "  ")));
        assert!(matches(Good::Furniture, Good::Furniture.category().name()));
    }
    #[derive(Component)]
    struct Root;
    fn publish(
        mut commands: Commands,
        root: Single<Entity, With<Root>>,
        search: Res<Search>,
        mut retained: Local<RetainedUi>,
    ) {
        retained.publish(&mut commands, *root, |p| bar(p, &search.query));
    }
    #[test]
    fn typing_filters_without_replacing_the_editor_or_losing_focus() {
        let mut app = App::new();
        let mut nav = Navigation::default();
        nav.open_tab(Screen::Country, 4);
        app.insert_resource(nav)
            .init_resource::<Search>()
            .init_resource::<InputFocus>()
            .add_systems(Update, (sync, publish).chain());
        app.world_mut().spawn((Root, Node::default()));
        app.update();
        let field = app
            .world_mut()
            .query_filtered::<Entity, With<SearchField>>()
            .single(app.world())
            .unwrap();
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(field, bevy::input_focus::FocusCause::Navigated);
        app.world_mut()
            .get_mut::<EditableText>(field)
            .unwrap()
            .editor_mut()
            .set_text("furniture");
        app.update();
        app.update();
        assert_eq!(app.world().resource::<Search>().query, "furniture");
        assert!(app.world().resource::<Search>().block_shortcuts);
        assert_eq!(app.world().resource::<InputFocus>().get(), Some(field));
        assert_eq!(
            app.world()
                .get::<EditableText>(field)
                .unwrap()
                .value()
                .to_string(),
            "furniture"
        );
        app.world_mut().resource_mut::<Search>().clear = true;
        app.update();
        assert_eq!(app.world().resource::<Search>().query, "");
        assert_eq!(
            app.world()
                .get::<EditableText>(field)
                .unwrap()
                .value()
                .to_string(),
            ""
        );
        app.world_mut()
            .resource_mut::<Navigation>()
            .open(Screen::Country);
        app.update();
        assert_eq!(app.world().resource::<InputFocus>().get(), None);
    }
}

#[cfg(test)]
mod shortcut_tests {
    use super::*;
    #[test]
    fn search_typing_does_not_queue_build_or_clock_shortcuts() {
        let mut app = App::new();
        let brand = crate::branding::BrandState {
            open: false,
            ..default()
        };
        let mut keys = ButtonInput::<KeyCode>::default();
        keys.press(KeyCode::KeyF);
        keys.press(KeyCode::Space);
        keys.press(KeyCode::KeyG);
        app.insert_resource(brand)
            .insert_resource(keys)
            .init_resource::<InputFocus>()
            .init_resource::<crate::runtime::Intents>()
            .insert_resource(Search {
                active: true,
                block_shortcuts: true,
                ..default()
            })
            .add_systems(Update, crate::runtime::keyboard);
        app.update();
        assert!(
            app.world()
                .resource::<crate::runtime::Intents>()
                .0
                .is_empty()
        );
    }
}

#[cfg(test)]
mod pointer_regression {
    use super::*;
    use bevy::{
        ecs::system::RunSystemOnce,
        input_focus::{AcquireFocus, InputFocusPlugin, pointer_focus::PointerFocusPlugin},
    };
    #[test]
    fn clicking_the_published_search_field_acquires_focus_and_blocks_steel_shortcut() {
        let mut app = App::new();
        app.add_plugins((
            bevy::input::InputPlugin,
            InputFocusPlugin,
            PointerFocusPlugin,
        ))
        .init_resource::<crate::runtime::Intents>()
        .insert_resource(crate::branding::BrandState {
            open: false,
            ..default()
        });
        let window = app
            .world_mut()
            .spawn((Window::default(), bevy::window::PrimaryWindow))
            .id();
        app.update();
        let root = app
            .world_mut()
            .spawn((Node::default(), ChildOf(window)))
            .id();
        app.world_mut()
            .run_system_once(move |mut commands: Commands| {
                crate::retained_ui::RetainedUi::default()
                    .publish(&mut commands, root, |parent| bar(parent, ""));
            })
            .unwrap();
        let field = app
            .world_mut()
            .query_filtered::<Entity, With<SearchField>>()
            .single(app.world())
            .unwrap();
        assert!(
            app.world()
                .get::<bevy::input_focus::tab_navigation::TabIndex>(field)
                .is_some()
        );
        // This is the focus-acquisition request emitted by a pointer click, not
        // a direct InputFocus::set that could hide a missing focusable marker.
        app.world_mut().trigger(AcquireFocus {
            focused_entity: field,
            window,
        });
        app.update();
        assert_eq!(app.world().resource::<InputFocus>().get(), Some(field));
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyL);
        // No Search resource: the raw focused-text guard must work on its own.
        app.world_mut()
            .run_system_once(crate::runtime::keyboard)
            .unwrap();
        assert!(
            app.world()
                .resource::<crate::runtime::Intents>()
                .0
                .is_empty()
        );
    }
}
