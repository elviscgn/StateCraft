//! Dock navigation owns no camera, province, or simulation state.
use bevy::prelude::*;
use statecraft_sim::Good;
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
    Rankings,
    Factories,
}
impl Screen {
    pub const ALL: [Self; 11] = [
        Self::Country,
        Self::Provinces,
        Self::Economy,
        Self::Trade,
        Self::Companies,
        Self::Diplomacy,
        Self::Military,
        Self::Technology,
        Self::Skills,
        Self::Rankings,
        Self::Factories,
    ];
    pub fn title(self) -> &'static str {
        match self {
            Self::Country => "Country",
            Self::Provinces => "Provinces",
            Self::Economy | Self::Trade | Self::Companies => "Economy",
            Self::Diplomacy => "Diplomacy",
            Self::Military => "Military",
            Self::Technology => "Technology",
            Self::Skills => "Skills",
            Self::Rankings => "Rankings",
            Self::Factories => "Factories",
        }
    }
    pub fn subtitle(self) -> &'static str {
        match self {
            Self::Country => "Treasury, budget and people",
            Self::Provinces => "Pick a province, then inspect its works and shortages",
            Self::Economy | Self::Trade | Self::Companies => {
                "Production, markets, trade and companies"
            }
            Self::Diplomacy => "Relations, blocs and claims",
            Self::Military => "Your war room",
            Self::Technology => "National research",
            Self::Skills => "National capabilities and country upgrades",
            Self::Rankings => "How nations compare on what the world measures",
            Self::Factories => "What each works is making and what it needs",
        }
    }
    pub fn icon(self) -> &'static str {
        match self {
            Self::Country => "country",
            Self::Provinces => "provinces",
            Self::Economy => "economy",
            Self::Trade => "trade",
            Self::Companies => "companies",
            Self::Diplomacy => "diplomacy",
            Self::Military => "military",
            Self::Technology => "research",
            Self::Skills => "skills",
            Self::Rankings => "rankings",
            Self::Factories => "industry",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Page {
    pub screen: Screen,
    pub tab: u8,
}
#[derive(Resource, Default)]
pub struct Navigation {
    pub screen: Option<Screen>,
    pub tab: u8,
    pub peek: bool,
    pub history: Vec<Page>,
    pub catalogue: Option<u8>,
    pub good: Option<Good>,
    pub order_amount: u32,
    /// Inventory shows the whole country's market stock instead of the state stockpile.
    pub inventory_country: bool,
    /// Orders go to market stock for plants instead of the state stockpile.
    pub order_for_plants: bool,
    /// Military: the war card opened to show its battles (attacker, defender).
    pub expanded_war: Option<(u16, u16)>,
    /// Military: the battle (province) shown in full; the rest are slim rows.
    pub battle: Option<u16>,
    /// The weapon in hand for FIGHT clicks; rifles until one is picked.
    pub weapon: Option<statecraft_sim::Good>,
    pub activity: bool,
    pub summary_hidden: bool,
    /// Session-only visibility; the project remains available in Economy › Today.
    pub project_visible: bool,
    /// Opt-in planning calculator; ordinary Markets opens with prices only.
    pub show_margins: bool,
    /// Trade figures held for reading while the world runs; never economic authority.
    pub trade_snapshot: Option<(
        statecraft_sim::CountryId,
        statecraft_sim::reporting::Summary,
    )>,
    /// Rankings › Graphs: `0` real GDP, `1` per person, `2` nominal, `3` population,
    /// `4` real GDP growth, `5`–`7` the chosen item's price, output and exports.
    pub chart_metric: u8,
    /// Chosen chart lines ([`crate::play::SERIES_WORLD`], continents, countries);
    /// `None` until the player first changes the default selection.
    pub chart_series: Option<Vec<u16>>,
    /// Rankings › GDP order: `0` total real GDP, `1` per person.
    pub gdp_sort: u8,
    /// Build catalogue › Industry: the goods category shown, and its page.
    pub build_category: u8,
    pub build_page: u8,
}
impl Navigation {
    pub fn order_amount(&self) -> u32 {
        if self.order_amount == 0 {
            10
        } else {
            self.order_amount
                .clamp(1, statecraft_sim::lanes::PURCHASE_MAX)
        }
    }
    pub fn page(&self) -> Option<Page> {
        self.screen.map(|screen| Page {
            screen,
            tab: self.tab,
        })
    }
    pub fn open(&mut self, screen: Screen) {
        let (screen, tab) = match screen {
            Screen::Trade => (Screen::Economy, 3),
            Screen::Companies => (Screen::Economy, 4),
            s => (s, 0),
        };
        self.open_tab(screen, tab);
    }
    pub fn open_tab(&mut self, screen: Screen, tab: u8) {
        if self.page() != Some(Page { screen, tab }) {
            if let Some(page) = self.page() {
                self.history.push(page);
            }
            self.screen = Some(screen);
            self.tab = tab;
        }
        // A management panel and the build catalogue never cover each other.
        self.catalogue = None;
        self.peek = false;
    }
    pub fn rail_screen(&self) -> Option<Screen> {
        match (self.screen, self.tab) {
            (Some(Screen::Economy), 3) => Some(Screen::Trade),
            (Some(Screen::Economy), 4) => Some(Screen::Companies),
            (s, _) => s,
        }
    }
    pub fn close(&mut self) {
        self.screen = None;
        self.history.clear();
        self.peek = false;
    }
    pub fn back(&mut self) {
        if let Some(page) = self.history.pop() {
            self.screen = Some(page.screen);
            self.tab = page.tab;
        } else {
            self.screen = None;
        }
        self.peek = false;
    }
    pub fn panel_width(&self, size: Vec2) -> f32 {
        (size.x - 176. - 16.).clamp(480., 880.)
    }
    pub fn covers(&self, p: Vec2, size: Vec2) -> bool {
        p.x < 176.
            || p.y < 56.
            || (self.screen.is_some() && !self.peek && p.x < 176. + self.panel_width(size))
            || (self.activity && p.x > size.x - 320. && p.y < 460.)
            || p.y > size.y - if self.catalogue.is_some() { 200. } else { 64. }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deep_links_and_economy_shortcuts_restore_the_previous_tab() {
        let mut nav = Navigation::default();
        nav.open(Screen::Country);
        nav.open(Screen::Economy);
        nav.open(Screen::Trade);
        assert_eq!(nav.rail_screen(), Some(Screen::Trade));
        nav.back();
        assert_eq!(nav.rail_screen(), Some(Screen::Economy));
        nav.close();
        assert!(nav.history.is_empty());
    }
    #[test]
    fn opening_a_panel_closes_the_build_catalogue() {
        let mut nav = Navigation {
            catalogue: Some(0),
            ..default()
        };
        nav.open(Screen::Economy);
        assert_eq!(nav.catalogue, None);
    }
}
