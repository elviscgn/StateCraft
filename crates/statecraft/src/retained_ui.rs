//! Retain the live UI while the existing panel builders describe its next values.
//!
//! Builders run in a reusable, presentation-only staging World. Only changed
//! authored components reach the live World; computed layout, scroll, focus,
//! hover and theme state stay there. Child slots retain entities until their
//! widget kind or command changes. Lists may add/remove rows, never whole panels.
use crate::ui::{Available, ButtonIcon, ButtonLabel, ClickAction, Field, ProvinceValue, Style};
use bevy::{ecs::world::CommandQueue, picking::hover::Hovered, prelude::*, ui_widgets::Button};
use std::collections::BTreeMap;

#[derive(Default)]
pub struct RetainedUi {
    staging: World,
    roots: BTreeMap<Entity, Vec<LiveNode>>,
}

struct LiveNode {
    entity: Entity,
    value: Value,
    children: Vec<LiveNode>,
}

// Keep this vocabulary explicit: these are authored UI properties, never
// renderer-generated components or simulation data.
#[derive(Clone)]
struct Value {
    node: Node,
    text: Option<Text>,
    font: Option<TextFont>,
    color: Option<TextColor>,
    image: Option<ImageNode>,
    background: Option<BackgroundColor>,
    border: Option<BorderColor>,
    shadow: Option<BoxShadow>,
    action: Option<ClickAction>,
    available: Option<Available>,
    style: Option<Style>,
    field: Option<Field>,
    province: Option<ProvinceValue>,
    label: bool,
    icon: bool,
    search: Option<String>,
}
impl Value {
    fn read(entity: EntityRef, column_parent: bool) -> Self {
        let mut node = entity.get::<Node>().cloned().unwrap_or_default();
        // Scroll content must keep its natural height instead of compressing
        // cards and rows until their text overlaps adjacent content.
        if column_parent && node.position_type != PositionType::Absolute {
            node.flex_shrink = 0.;
        }
        Self {
            node,
            text: entity.get::<Text>().cloned(),
            font: entity.get::<TextFont>().cloned(),
            color: entity.get::<TextColor>().copied(),
            image: entity.get::<ImageNode>().cloned(),
            background: entity.get::<BackgroundColor>().copied(),
            border: entity.get::<BorderColor>().copied(),
            shadow: entity.get::<BoxShadow>().cloned(),
            action: entity.get::<ClickAction>().copied(),
            available: entity.get::<Available>().copied(),
            style: entity.get::<Style>().copied(),
            field: entity.get::<Field>().copied(),
            province: entity.get::<ProvinceValue>().copied(),
            label: entity.contains::<ButtonLabel>(),
            icon: entity.contains::<ButtonIcon>(),
            search: entity
                .get::<bevy::text::EditableText>()
                .filter(|_| entity.contains::<crate::item_search::SearchField>())
                .map(|v| v.value().to_string()),
        }
    }
    fn compatible(&self, old: &Self) -> bool {
        self.text.is_some() == old.text.is_some()
            && self.image.is_some() == old.image.is_some()
            // Never move keyboard focus onto a different command at the same slot.
            && self.action == old.action
            && self.field == old.field
            && self.province == old.province
            && self.label == old.label
            && self.icon == old.icon
            && self.search.is_some() == old.search.is_some()
    }
    fn apply(&self, old: Option<&Self>, commands: &mut EntityCommands) {
        if old.is_none_or(|v| v.node != self.node) {
            commands.insert(self.node.clone());
        }
        macro_rules! property {
            ($field:ident, $ty:ty) => {
                if old.is_none_or(|v| v.$field != self.$field) {
                    if let Some(value) = &self.$field {
                        commands.insert(value.clone());
                    } else if old.is_some_and(|v| v.$field.is_some()) {
                        commands.remove::<$ty>();
                    }
                }
            };
        }
        property!(text, Text);
        property!(font, TextFont);
        property!(color, TextColor);
        let image_changed = match (old.and_then(|v| v.image.as_ref()), self.image.as_ref()) {
            (Some(a), Some(b)) => {
                a.color != b.color
                    || a.image != b.image
                    || a.texture_atlas != b.texture_atlas
                    || a.flip_x != b.flip_x
                    || a.flip_y != b.flip_y
                    || a.rect != b.rect
                    || a.image_mode != b.image_mode
                    || a.visual_box != b.visual_box
            }
            (None, None) => false,
            _ => true,
        };
        if image_changed {
            if let Some(image) = &self.image {
                commands.insert(image.clone());
            } else {
                commands.remove::<ImageNode>();
            }
        }
        property!(background, BackgroundColor);
        property!(border, BorderColor);
        property!(shadow, BoxShadow);
        property!(action, ClickAction);
        property!(available, Available);
        property!(style, Style);
        property!(field, Field);
        property!(province, ProvinceValue);
        if old.is_none() {
            if let Some(query) = &self.search {
                let mut text = bevy::text::EditableText::new(query);
                text.max_characters = Some(80);
                commands.insert((
                    crate::item_search::SearchField,
                    bevy::ui_widgets::TextInput,
                    text,
                ));
            }
            if self.action.is_some() {
                commands.insert((Button, Hovered::default()));
            }
            if self.label {
                commands.insert(ButtonLabel);
            }
            if self.icon {
                commands.insert(ButtonIcon);
            }
        }
    }
}

impl RetainedUi {
    pub fn publish(
        &mut self,
        commands: &mut Commands,
        root: Entity,
        build: impl FnOnce(&mut ChildSpawnerCommands),
    ) {
        let staging_root = self.staging.spawn_empty().id();
        let mut queue = CommandQueue::default();
        Commands::new(&mut queue, &self.staging)
            .entity(staging_root)
            .with_children(build);
        queue.apply(&mut self.staging);
        reconcile(
            &self.staging,
            staging_root,
            commands,
            root,
            self.roots.entry(root).or_default(),
        );
        self.staging.despawn(staging_root);
    }
}

fn reconcile(
    staging: &World,
    source: Entity,
    commands: &mut Commands,
    parent: Entity,
    live: &mut Vec<LiveNode>,
) {
    let children = staging
        .get::<Children>(source)
        .map(|c| c.len())
        .unwrap_or(0);
    for old in live.drain(children.min(live.len())..) {
        commands.entity(old.entity).despawn();
    }
    for (slot, child) in staging
        .get::<Children>(source)
        .into_iter()
        .flatten()
        .enumerate()
    {
        let value = Value::read(
            staging.entity(*child),
            staging
                .get::<Node>(source)
                .is_some_and(|n| n.flex_direction == FlexDirection::Column),
        );
        if slot < live.len() && !value.compatible(&live[slot].value) {
            commands.entity(live[slot].entity).despawn();
            let entity = commands.spawn_empty().id();
            value.apply(None, &mut commands.entity(entity));
            live[slot] = LiveNode {
                entity,
                value,
                children: Vec::new(),
            };
            // Reinsert at its original slot, preserving sibling order.
            commands.entity(parent).insert_children(slot, &[entity]);
        } else if slot == live.len() {
            let entity = commands.spawn_empty().id();
            value.apply(None, &mut commands.entity(entity));
            commands.entity(parent).add_child(entity);
            live.push(LiveNode {
                entity,
                value,
                children: Vec::new(),
            });
        } else {
            let old = &mut live[slot];
            value.apply(Some(&old.value), &mut commands.entity(old.entity));
            old.value = value;
        }
        let node = &mut live[slot];
        reconcile(staging, *child, commands, node.entity, &mut node.children);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        runtime::{Action, Intents},
        ui,
    };
    use bevy::ui_widgets::Activate;

    #[derive(Resource)]
    struct Data {
        count: u32,
        extra: bool,
        action: Action,
    }
    #[derive(Component)]
    struct Root;
    fn publish(
        mut commands: Commands,
        data: Res<Data>,
        root: Single<Entity, With<Root>>,
        mut ui: Local<RetainedUi>,
    ) {
        ui.publish(&mut commands, *root, |p| {
            ui::control(p, "Step", data.action, Val::Auto, Style::Button, None, None);
            ui::label(p, data.count.to_string(), 14., ui::INK);
            if data.extra {
                ui::label(p, "New row", 14., ui::INK);
            }
        });
    }
    fn setup() -> (App, Entity) {
        let mut app = App::new();
        app.insert_resource(Data {
            count: 0,
            extra: false,
            action: Action::Step,
        })
        .init_resource::<Intents>()
        .add_observer(ui::activate)
        .add_systems(Update, publish);
        let root = app
            .world_mut()
            .spawn((Root, Node::default(), ScrollPosition(Vec2::new(0., 72.))))
            .id();
        app.update();
        (app, root)
    }
    #[test]
    fn text_updates_preserve_entities_focus_scroll_theme_and_unchanged_components() {
        let (mut app, root) = setup();
        let children = app.world().get::<Children>(root).unwrap().to_vec();
        let button = children[0];
        let value = children[1];
        app.insert_resource(bevy::input_focus::InputFocus::from_entity(button));
        app.world_mut().get_mut::<TextColor>(value).unwrap().0 = Color::BLACK;
        let label = app.world().get::<Children>(button).unwrap()[0];
        app.world_mut()
            .get_mut::<TextFont>(label)
            .unwrap()
            .font_size = bevy::text::FontSize::Px(19.);
        app.world_mut().resource_mut::<Data>().count = 42;
        app.update();
        assert_eq!(
            app.world().get::<Children>(root).unwrap().to_vec(),
            children
        );
        assert_eq!(app.world().get::<Text>(value).unwrap().0, "42");
        assert_eq!(app.world().get::<TextColor>(value).unwrap().0, Color::BLACK);
        assert_eq!(
            app.world().get::<TextFont>(label).unwrap().font_size,
            bevy::text::FontSize::Px(19.)
        );
        assert_eq!(app.world().get::<ScrollPosition>(root).unwrap().0.y, 72.);
        assert_eq!(
            app.world()
                .resource::<bevy::input_focus::InputFocus>()
                .get(),
            Some(button)
        );
        app.world_mut().trigger(Activate { entity: button });
        assert_eq!(app.world().resource::<Intents>().0, vec![Action::Step]);
        app.world_mut().resource_mut::<Data>().extra = true;
        app.update();
        let expanded = app.world().get::<Children>(root).unwrap().to_vec();
        assert_eq!(&expanded[..2], &children);
        assert_eq!(expanded.len(), 3);
        app.world_mut().resource_mut::<Data>().extra = false;
        app.update();
        assert_eq!(
            app.world().get::<Children>(root).unwrap().to_vec(),
            children
        );
        assert!(app.world().get_entity(expanded[2]).is_err());
    }
    #[test]
    fn a_changed_command_replaces_its_button_and_disabled_buttons_cannot_activate() {
        let (mut app, root) = setup();
        let old = app.world().get::<Children>(root).unwrap()[0];
        app.world_mut().resource_mut::<Data>().action = Action::Save;
        app.update();
        let new = app.world().get::<Children>(root).unwrap()[0];
        assert_ne!(old, new);
        assert!(app.world().get_entity(old).is_err());
        app.world_mut().trigger(Activate { entity: new });
        assert_eq!(app.world().resource::<Intents>().0, vec![Action::Save]);
        app.world_mut().get_mut::<Available>(new).unwrap().0 = false;
        app.world_mut().trigger(Activate { entity: new });
        assert_eq!(app.world().resource::<Intents>().0.len(), 1);
    }
}
