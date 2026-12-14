//! The machine processing tables as JEI categories.
//!
//! Modpacks verify machine recipes through JEI categories rather than data-pack
//! files; this port's machine tables are runtime constants in [`crate::runtime`],
//! so the link is a JEI plugin: one category per machine whose table the slice
//! carries, every entry registered from the same constant the machine ticks
//! against — a recipe can never be listed without being runnable, nor run
//! without being listed. The steam machines' entries come from
//! [`SIMPLE_STEAM_RECIPES`]; the LV macerator and mixer, and the steam alloy
//! smelter's copper+tin recipe, are the three hand-carried tables in `runtime`.
//!
//! Two registration phases matter, in this order ([`JeiPlugin`]'s contract):
//! [`register_categories`] — no host — hands JEI the categories, and
//! [`register_recipes`] — with a [`ClientHost`] — fills them. Item keys are
//! interned at runtime, so the tab-icon stacks, built from machine-block ids,
//! resolve in `register_recipes` and land in the shared [`Icons`] map the
//! categories read when JEI draws their tabs; before that phase an icon reads
//! as `None` and JEI falls back to its default.
//!
//! Wiring: `Cargo.toml` path-depends on the SDK's built-in JEI crate (the
//! native builder recognises that path and links the SDK's copy), and the
//! dependency is optional on both sides with this module behind the matching
//! `jei` cargo feature, so a default build compiles nothing here and links no
//! built-in — the shape the installed launcher can verify (its same-build
//! dependency check rejects built-in links even when optional;
//! sunrise-org/sunrise-launcher#734). `sunrise-mod.toml`'s declaration stays
//! commented out until that fix ships; then `--features jei` with the
//! declaration restored is the whole re-enablement. [`crate::Mod`]'s
//! `#[subscribe]` listener registers the plugin when JEI posts its
//! `RegisterJeiPluginsEvent`; with the built-in extra disabled the event never
//! posts and this stays inert.
//!
//! Not carried: recipe catalysts (the U-key jump from a machine's own item to
//! its category) — that phase gets no host either, and resolving the machine
//! stacks would need the same deferred trick the icons use, which catalyst
//! registration cannot take. The gap is noted in notes.md.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use mod_api::{ClientHost, DrawContext, Identifier, ItemStack, Text};

use jei::{
    CategoryIcon, CategoryRegistration, FocusGroup, JeiPlugin, RecipeCategory, RecipeLayoutBuilder,
    RecipeRegistration, RecipeSlot, RecipeTypeId, RegisteredRecipe, TypedIngredient,
};

use crate::runtime::{
    ALLOY_SMELTER_BRONZE_INGOTS, ALLOY_SMELTER_COPPER, ALLOY_SMELTER_EUT, ALLOY_SMELTER_TIN,
    BRONZE_DUST_ITEM, BRONZE_INGOT_ITEM, COPPER_DUST_ITEM, MACERATOR_DURATION, MACERATOR_EUT,
    MACERATOR_ORES, MIXER_BRONZE_DUST, MIXER_COPPER_DUST, MIXER_DURATION, MIXER_EUT,
    MIXER_TIN_DUST, SIMPLE_STEAM_COMPRESSOR, SIMPLE_STEAM_CONVERSION, SIMPLE_STEAM_EXTRACTOR,
    SIMPLE_STEAM_FORGE_HAMMER, SIMPLE_STEAM_RECIPES, TIN_DUST_ITEM,
};

// The machine blocks whose tabs carry the categories. The ids mirror the
// private ones in lib.rs — repeated here rather than widened there, so the
// port's glue keeps its names to itself.
const LV_MACERATOR: &str = "gtceu:lv_macerator";
const LV_MIXER: &str = "gtceu:lv_mixer";
const STEAM_MACERATOR: &str = "gtceu:lp_steam_macerator";
const STEAM_ALLOY_SMELTER: &str = "gtceu:lp_steam_alloy_smelter";

// The category ids and the lang keys of their titles (`assets/gtceu/lang`).
const CAT_MACERATOR: &str = "gtceu:macerator";
const CAT_MIXER: &str = "gtceu:mixer";
const CAT_STEAM_MACERATOR: &str = "gtceu:lp_steam_macerator";
const CAT_STEAM_ALLOY: &str = "gtceu:lp_steam_alloy_smelter";

/// One machine operation as JEI sees it: the inputs and output as resolved
/// stacks, plus the numbers the card states. The counts are the recipe's own
/// — the machines accept more and spend only what they need — and the
/// copper+tin pair shows its dust forms with the thresholds on the card.
struct MachineRecipe {
    inputs: Vec<ItemStack>,
    output: ItemStack,
    stats: Stats,
}

/// What a card states beside its slots, in the unit its machine burns.
#[derive(Clone, Copy)]
enum Stats {
    /// A steam machine: the doubled duration and the millibuckets of steam a
    /// tick burns, GTM's low-pressure `recipeModifier` already applied.
    Steam { duration: u32, mb_per_tick: i32 },
    /// An electric machine: the duration and the EU a tick draws.
    Electric { duration: u32, eu_per_tick: i32 },
}

impl Stats {
    /// The card's one-line statement: duration and rate.
    fn line(&self) -> String {
        match *self {
            Stats::Steam {
                duration,
                mb_per_tick,
            } => {
                format!("{duration} t | {mb_per_tick} mB/t")
            }
            Stats::Electric {
                duration,
                eu_per_tick,
            } => {
                format!("{duration} t | {eu_per_tick} EU/t")
            }
        }
    }
}

/// How a category's cards place their inputs: the single-input machines, or
/// the copper+tin pair stacked on the left.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Layout {
    One,
    Two,
}

/// The icon stacks, resolved once `register_recipes` hands us a host: item
/// keys are interned at runtime, and categories register before that phase.
#[derive(Default)]
struct Icons(Mutex<HashMap<String, TypedIngredient>>);

/// One machine's category: its id, its title's lang key, the block whose item
/// draws its tab, and how its cards lay out.
struct MachineCategory {
    id: &'static str,
    title_key: &'static str,
    icon_block: &'static str,
    layout: Layout,
    icons: Arc<Icons>,
}

impl MachineCategory {
    fn new(
        id: &'static str,
        title_key: &'static str,
        icon_block: &'static str,
        layout: Layout,
        icons: Arc<Icons>,
    ) -> Self {
        Self {
            id,
            title_key,
            icon_block,
            layout,
            icons,
        }
    }
}

impl RecipeCategory for MachineCategory {
    fn recipe_type(&self) -> RecipeTypeId {
        RecipeTypeId::new(self.id)
    }

    fn title(&self) -> Text {
        Text::translate(self.title_key, vec![])
    }

    fn width(&self) -> i32 {
        90
    }

    fn height(&self) -> i32 {
        match self.layout {
            Layout::One => 42,
            Layout::Two => 54,
        }
    }

    fn icon(&self) -> Option<CategoryIcon> {
        let icons = self.icons.0.lock().ok()?;
        icons
            .get(self.icon_block)
            .cloned()
            .map(CategoryIcon::Ingredient)
    }

    fn set_recipe(
        &self,
        builder: &mut RecipeLayoutBuilder,
        recipe: &RegisteredRecipe,
        _focuses: &FocusGroup,
    ) {
        let Some(data) = recipe.downcast_ref::<MachineRecipe>() else {
            return;
        };
        match self.layout {
            Layout::One => {
                if let Some(input) = data.inputs.first() {
                    builder.add_input_slot(7, 8).add_item_stack(input.clone());
                }
                builder
                    .add_output_slot(65, 8)
                    .add_item_stack(data.output.clone());
            }
            Layout::Two => {
                if let Some(first) = data.inputs.first() {
                    builder.add_input_slot(7, 2).add_item_stack(first.clone());
                }
                if let Some(second) = data.inputs.get(1) {
                    builder.add_input_slot(7, 22).add_item_stack(second.clone());
                }
                builder
                    .add_output_slot(65, 12)
                    .add_item_stack(data.output.clone());
            }
        }
    }

    fn draw(
        &self,
        recipe: &RegisteredRecipe,
        _slots: &[RecipeSlot],
        draw: &mut dyn DrawContext,
        origin: [f32; 2],
        _mouse: [f32; 2],
        _gui_ticks: i32,
    ) {
        let Some(data) = recipe.downcast_ref::<MachineRecipe>() else {
            return;
        };
        let (arrow_y, stats_y) = match self.layout {
            Layout::One => (12.0, 30.0),
            Layout::Two => (17.0, 44.0),
        };
        draw.text(
            "->",
            [origin[0] + 41.0, origin[1] + arrow_y],
            0xFF404040,
            false,
        );
        draw.text(
            &data.stats.line(),
            [origin[0] + 7.0, origin[1] + stats_y],
            0xFF606060,
            false,
        );
    }
}

/// One resolved stack: the id must exist in the running game — every id here
/// is this mod's own or a vanilla one — and a key that does not resolve drops
/// the recipe rather than leaving JEI a ghost slot.
fn stack(host: &dyn ClientHost, id: &str, count: u32) -> Option<ItemStack> {
    let key = host.item_key(&Identifier::parse_namespaced(id)?)?;
    ItemStack::new(key, count.max(1))
}

/// The mod's JEI plugin: the machine categories and their recipes.
#[derive(Default)]
pub struct GtceuJeiPlugin {
    icons: Arc<Icons>,
}

impl GtceuJeiPlugin {
    fn category(
        &self,
        id: &'static str,
        title_key: &'static str,
        icon_block: &'static str,
        layout: Layout,
    ) -> Arc<MachineCategory> {
        Arc::new(MachineCategory::new(
            id,
            title_key,
            icon_block,
            layout,
            self.icons.clone(),
        ))
    }

    /// Resolve every tab icon once, ahead of the recipes: each category's tab
    /// reads the map when JEI draws it.
    fn seed_icons(&self, host: &dyn ClientHost) {
        let mut icons = self.icons.0.lock().unwrap_or_else(|e| e.into_inner());
        for id in [
            LV_MACERATOR,
            LV_MIXER,
            STEAM_MACERATOR,
            STEAM_ALLOY_SMELTER,
            SIMPLE_STEAM_EXTRACTOR,
            SIMPLE_STEAM_COMPRESSOR,
            SIMPLE_STEAM_FORGE_HAMMER,
        ] {
            if let Some(ingredient) = stack(host, id, 1) {
                icons.insert(id.to_owned(), TypedIngredient::Item(ingredient));
            }
        }
    }
}

impl JeiPlugin for GtceuJeiPlugin {
    fn plugin_uid(&self) -> String {
        "gtceu:jei_plugin".to_owned()
    }

    fn register_categories(&self, registration: &mut CategoryRegistration) {
        // The two LV machines, then the steam side: the macerator and the alloy
        // smelter carry hand-written tables, and the three remaining simple
        // machines read `SIMPLE_STEAM_RECIPES` (the furnace's and the rock
        // crusher's are empty, as their tables say, and get no category).
        registration.add_category(self.category(
            CAT_MACERATOR,
            "block.gtceu.lv_macerator",
            LV_MACERATOR,
            Layout::One,
        ));
        registration.add_category(self.category(
            CAT_MIXER,
            "block.gtceu.lv_mixer",
            LV_MIXER,
            Layout::Two,
        ));
        registration.add_category(self.category(
            CAT_STEAM_MACERATOR,
            "block.gtceu.lp_steam_macerator",
            STEAM_MACERATOR,
            Layout::One,
        ));
        registration.add_category(self.category(
            CAT_STEAM_ALLOY,
            "block.gtceu.lp_steam_alloy_smelter",
            STEAM_ALLOY_SMELTER,
            Layout::Two,
        ));
        registration.add_category(self.category(
            SIMPLE_STEAM_EXTRACTOR,
            "block.gtceu.lp_steam_extractor",
            SIMPLE_STEAM_EXTRACTOR,
            Layout::One,
        ));
        registration.add_category(self.category(
            SIMPLE_STEAM_COMPRESSOR,
            "block.gtceu.lp_steam_compressor",
            SIMPLE_STEAM_COMPRESSOR,
            Layout::One,
        ));
        registration.add_category(self.category(
            SIMPLE_STEAM_FORGE_HAMMER,
            "block.gtceu.lp_steam_forge_hammer",
            SIMPLE_STEAM_FORGE_HAMMER,
            Layout::One,
        ));
    }

    fn register_recipes(&self, host: &dyn ClientHost, registration: &mut RecipeRegistration) {
        self.seed_icons(host);

        // The macerator's ore table, shared by the LV and the steam machines:
        // every entry of `MACERATOR_ORES` — the counts ride along, so
        // cassiterite's four show beside the default two.
        let ore_recipes = |steam: bool| {
            let stats = if steam {
                Stats::Steam {
                    duration: MACERATOR_DURATION * 2,
                    mb_per_tick: MACERATOR_EUT * SIMPLE_STEAM_CONVERSION,
                }
            } else {
                Stats::Electric {
                    duration: MACERATOR_DURATION,
                    eu_per_tick: MACERATOR_EUT,
                }
            };
            MACERATOR_ORES
                .iter()
                .filter_map(|(input, output, count)| {
                    Some(MachineRecipe {
                        inputs: vec![stack(host, input, 1)?],
                        output: stack(host, output, *count)?,
                        stats,
                    })
                })
                .collect::<Vec<_>>()
        };
        registration.add_recipes(RecipeTypeId::new(CAT_MACERATOR), ore_recipes(false));
        registration.add_recipes(RecipeTypeId::new(CAT_STEAM_MACERATOR), ore_recipes(true));

        // The mixer's bronze recipe: three copper dust and one tin dust for
        // four bronze dust, dust-only, as `mixer_result` matches.
        if let (Some(copper), Some(tin), Some(output)) = (
            stack(host, COPPER_DUST_ITEM, MIXER_COPPER_DUST),
            stack(host, TIN_DUST_ITEM, MIXER_TIN_DUST),
            stack(host, BRONZE_DUST_ITEM, MIXER_BRONZE_DUST),
        ) {
            registration.add_recipes(
                RecipeTypeId::new(CAT_MIXER),
                [MachineRecipe {
                    inputs: vec![copper, tin],
                    output,
                    stats: Stats::Electric {
                        duration: MIXER_DURATION,
                        eu_per_tick: MIXER_EUT,
                    },
                }],
            );
        }

        // The steam alloy smelter's bronze recipe: at least three copper and one
        // tin between its two slots, in any arrangement and in dust or ingot
        // form — shown in the dust forms the recipe names, thresholds stated.
        if let (Some(copper), Some(tin), Some(output)) = (
            stack(host, COPPER_DUST_ITEM, ALLOY_SMELTER_COPPER),
            stack(host, TIN_DUST_ITEM, ALLOY_SMELTER_TIN),
            stack(host, BRONZE_INGOT_ITEM, ALLOY_SMELTER_BRONZE_INGOTS),
        ) {
            registration.add_recipes(
                RecipeTypeId::new(CAT_STEAM_ALLOY),
                [MachineRecipe {
                    inputs: vec![copper, tin],
                    output,
                    stats: Stats::Steam {
                        duration: crate::runtime::STEAM_ALLOY_SMELTER_DURATION,
                        mb_per_tick: ALLOY_SMELTER_EUT
                            * crate::runtime::STEAM_ALLOY_SMELTER_CONVERSION,
                    },
                }],
            );
        }

        // The three simple steam machines: every entry of the shared table, in
        // the machine's own category, so a listed recipe is always a runnable one.
        for machine in [
            SIMPLE_STEAM_EXTRACTOR,
            SIMPLE_STEAM_COMPRESSOR,
            SIMPLE_STEAM_FORGE_HAMMER,
        ] {
            let recipes = SIMPLE_STEAM_RECIPES
                .iter()
                .filter(|(m, _, _)| *m == machine)
                .filter_map(|(_, input, recipe)| {
                    Some(MachineRecipe {
                        inputs: vec![stack(host, input, recipe.input_count)?],
                        output: stack(host, recipe.output, recipe.output_count)?,
                        stats: Stats::Steam {
                            duration: recipe.duration,
                            mb_per_tick: recipe.mb_per_tick,
                        },
                    })
                })
                .collect::<Vec<_>>();
            if !recipes.is_empty() {
                registration.add_recipes(RecipeTypeId::new(machine), recipes);
            }
        }
    }
}
