//! Panel routing is presentation-only: it has no access to the scene camera.
use bevy::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Country,
    Provinces,
    Economy,
    Trade,
    Companies,
    Diplomacy,
    Military,
    Technology,
    Skills,
}
impl Screen {
    pub const ALL: [Self; 9] = [
        Self::Country,
        Self::Provinces,
        Self::Economy,
        Self::Trade,
        Self::Companies,
        Self::Diplomacy,
        Self::Military,
        Self::Technology,
        Self::Skills,
    ];
    pub fn title(self) -> &'static str {
        match self {
            Self::Country => "Country",
            Self::Provinces => "Provinces",
            Self::Economy => "Economy",
            Self::Trade => "Trade",
            Self::Companies => "Companies",
            Self::Diplomacy => "Diplomacy",
            Self::Military => "Military",
            Self::Technology => "Technology",
            Self::Skills => "Skills",
        }
    }
}
#[derive(Resource, Default)]
pub struct Navigation {
    pub screen: Option<Screen>,
    pub peek: bool,
    pub history: Vec<Screen>,
    pub catalogue: Option<u8>,
}
impl Navigation {
    pub fn open(&mut self, screen: Screen) {
        if self.screen != Some(screen) {
            if let Some(old) = self.screen {
                self.history.push(old);
            }
            self.screen = Some(screen);
        }
        self.peek = false;
    }
    pub fn close(&mut self) {
        self.screen = None;
        self.history.clear();
        self.peek = false;
    }
    pub fn back(&mut self) {
        self.screen = self.history.pop();
        self.peek = false;
    }
    pub fn covers(&self, p: Vec2, size: Vec2) -> bool {
        p.x < 176.
            || p.y < 56.
            || (p.y < 120. && p.x > size.x * 0.45 && p.x < size.x * 0.8)
            || (self.screen.is_some() && !self.peek && p.x < (size.x - 340.).min(1056.))
            || p.y > size.y - if self.catalogue.is_some() { 190. } else { 64. }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deep_links_have_a_back_stack() {
        let mut nav = Navigation::default();
        nav.open(Screen::Country);
        nav.open(Screen::Economy);
        nav.open(Screen::Trade);
        nav.back();
        assert_eq!(nav.screen, Some(Screen::Economy));
        nav.close();
        assert!(nav.history.is_empty());
    }
}
