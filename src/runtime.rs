// Pure GregTech CEu arithmetic (standalone crate lib, injected as
// `crate::game::gtceu`). No game access lives here: the solid boiler's heat,
// burn and steam, the steam turbine's operation and energy, the LV macerator's
// progress and cost, the one recipe the slice carries, and the two adjacent
// transfers.
//
// Every number below is upstream's own, read from GregTechCEu/GregTech-Modern
// at tag `v7.0.2-1.21.1` (commit f6200e0):
//
// - `SteamBoilerMachine`: steam tank 16 buckets (:98), water tank 16 buckets
//   (:102), max temperature 500 at low pressure (:245-247), +1 degree every 24
//   ticks while burning (:174-182), -1 every 45 ticks while cooling
//   (:236-243), steam every 10 ticks above 100 degrees
//   (fill = base * temperature / max / 2, :192-201), 1 mB of water a fill
//   (:195), an explosion at 2.0 when water returns after a dry spell
//   (:202-206), 4 buckets vented into a full steam tank (:227), and steam
//   pushed to adjacent fluid handlers every 5 ticks (:139-157).
// - `ConfigHolder`: `smallBoilers.solidBoilerBaseOutput` 120 (:577).
// - `SteamBoilerLogic` + `SmallBoilerLogic`: the fuel is any item with a
//   smelting burn time, and the small boiler's operation lasts burnTime * 12
//   ticks (:19-21).
// - `FuelRecipes`: the steam turbine's fuel is 640 mB steam -> 4 mB distilled
//   water, 10 ticks, -32 EU/t (:154-159).
// - `WorkableTieredMachine`: an LV machine's buffer is V[LV] * 64 = 2,048 EU
//   (:88-99), one amp, V[LV] = 32 (`GTValues`:45-46).
// - `GTMachineUtils`: the steam turbine's tank at LV is 16 buckets (:116-117).
// - `OreRecipeHandler`: the macerator's ore recipe is 1 ore -> 2 crushed ore,
//   EUt 2, duration 400 (:118-135), with no byproduct for iron
//   (`OreProperty.getOreByProduct` returns NULL; no material sets one).
//
// See `../../FINDINGS.md` for the file-and-line record and the arithmetic.

/// `SteamBoilerMachine.createWaterTank`: 16 buckets, in.
pub const WATER_TANK_MB: i32 = 16_000;
/// `SteamBoilerMachine.createSteamTank`: 16 buckets, out.
pub const STEAM_TANK_MB: i32 = 16_000;
/// `SteamBoilerMachine.getMaxTemperature()` at low pressure.
pub const MAX_TEMPERATURE: u32 = 500;
/// `ConfigHolder.machines.smallBoilers.solidBoilerBaseOutput`, mB a second.
pub const BASE_STEAM_OUTPUT: u32 = 120;
/// `SteamBoilerMachine.updateCurrentTemperature`: steam starts at 100 degrees.
pub const MIN_STEAM_TEMPERATURE: u32 = 100;
/// The `getOffsetTimer() % 10 == 0` gate on one steam step.
pub const STEAM_INTERVAL: u32 = 10;
/// The `getOffsetTimer() % 24 == 0` gate on one degree at low pressure.
pub const HEAT_INTERVAL: u32 = 24;
/// `SteamBoilerMachine.getCooldownInterval()` at low pressure.
pub const COOLDOWN_INTERVAL: u32 = 45;
/// `SteamBoilerMachine.getCoolDownRate()`: one degree a cooldown.
pub const COOLDOWN_RATE: u32 = 1;
/// `SmallBoilerLogic.modifyBurnTime`: a fuel's smelting burn time times twelve.
pub const BURN_MULTIPLIER: u32 = 12;
/// The 4 buckets `SteamBoilerMachine` vents into a full steam tank.
pub const VENT_MB: i32 = 4_000;
/// The dry-boil explosion's power (`SteamBoilerMachine` `doExplosion(2.0f)`).
pub const EXPLOSION_POWER: f32 = 2.0;

/// The steam turbine's steam tank at LV (`steamGeneratorTankSizeFunction`).
pub const TURBINE_STEAM_TANK_MB: i32 = 16_000;
/// Its distilled-water tank: the same scaling function, on the output side.
pub const TURBINE_OUTPUT_TANK_MB: i32 = 16_000;
/// An LV machine's energy buffer: `V[tier] * 64`.
pub const TURBINE_CAPACITY: i32 = 2_048;
/// `FuelRecipes`' steam entry: millibuckets of steam one operation burns.
pub const TURBINE_STEAM_PER_OPERATION: i32 = 640;
/// ... its duration, in ticks.
pub const TURBINE_DURATION: u32 = 10;
/// ... its output: `-EUt(-V[LV])`, 32 EU a tick.
pub const TURBINE_EU_PER_TICK: i32 = 32;
/// ... and its distilled water, in millibuckets.
pub const TURBINE_DISTILLED_WATER_MB: i32 = 4;
/// The most one adjacent transfer moves: one amp at LV.
pub const TURBINE_MAX_TRANSFER: i32 = 32;

/// The LV macerator's energy buffer: `V[tier] * 64`.
pub const MACERATOR_CAPACITY: i32 = 2_048;
/// `OreRecipeHandler`'s ore recipe: EU a tick.
pub const MACERATOR_EUT: i32 = 2;
/// ... its duration, in ticks.
pub const MACERATOR_DURATION: u32 = 400;
/// ... and its default output count: one ore block gives two crushed ores.
/// `OreRecipeHandler`'s formula is `oreMultiplier * 2 * oreTypeMultiplier`
/// and no ore this slice carries is a `doubleDrops` type, so only the
/// material's multiplier moves it — cassiterite's `ore(2, 1)` quadruples
/// through [`MACERATOR_ORES`], where the default stays two.
pub const MACERATOR_CRUSHED: u32 = 2;

/// The LV mixer's energy buffer: the same `V[tier] * 64` as the macerator's.
pub const MIXER_CAPACITY: i32 = 2_048;
/// `MixerRecipes`' bronze recipe: EU a tick — `VA[ULV]`, which GTM 7.0.2's voltage
/// table (`GTValues.VA = {7, 30, 120, ...}`) puts at 7. (There is no ULV mixer:
/// `registerSimpleMachines` runs on `ELECTRIC_TIERS`, which starts at LV, so the
/// recipe's 7 EU run on an LV machine.)
pub const MIXER_EUT: i32 = 7;
/// ... its duration, in ticks.
pub const MIXER_DURATION: u32 = 400;
/// ... its inputs: three copper dust ...
pub const MIXER_COPPER_DUST: u32 = 3;
/// ... and one tin dust ...
pub const MIXER_TIN_DUST: u32 = 1;
/// ... for four bronze dust.
pub const MIXER_BRONZE_DUST: u32 = 4;

/// GTM's `MachineRecipeLoader.alloySmelterList` bronze entry: EU a tick.
pub const ALLOY_SMELTER_EUT: i32 = 16;
/// ... its duration, in ticks: the output amount (4) times 50.
pub const ALLOY_SMELTER_DURATION: u32 = 200;
/// ... its inputs: three copper — dust or ingot, GTM registers all four
/// input-form variants (ingot+dust, dust+ingot, ingot+ingot, dust+dust) ...
pub const ALLOY_SMELTER_COPPER: u32 = 3;
/// ... and one tin — dust or ingot ...
pub const ALLOY_SMELTER_TIN: u32 = 1;
/// ... for four bronze **ingots**: every variant's output is registered
/// through `ChemicalHelper.get(ingot, ...)`, dust included.
pub const ALLOY_SMELTER_BRONZE_INGOTS: u32 = 4;

/// The dust items the bronze recipe reads and writes.
pub const COPPER_DUST_ITEM: &str = "gtceu:copper_dust";
pub const TIN_DUST_ITEM: &str = "gtceu:tin_dust";
pub const BRONZE_DUST_ITEM: &str = "gtceu:bronze_dust";
/// The ingot forms the alloy smelter reads and writes.
pub const COPPER_INGOT_ITEM: &str = "gtceu:copper_ingot";
pub const TIN_INGOT_ITEM: &str = "gtceu:tin_ingot";
pub const BRONZE_INGOT_ITEM: &str = "gtceu:bronze_ingot";

// ---------------------------------------------------------------------------
// The LP steam macerator
// ---------------------------------------------------------------------------

/// `SimpleSteamMachine.createSteamTank`: 16 buckets, `IO.IN`.
pub const STEAM_MACERATOR_TANK_MB: i32 = 16_000;
/// `SimpleSteamMachine.getConversionRate` at low pressure: millibuckets of
/// steam one EU of the recipe's `EUt` turns into.
pub const STEAM_MACERATOR_CONVERSION: i32 = 1;
/// `SimpleSteamMachine.recipeModifier`: a low-pressure machine doubles every
/// recipe's duration (and refuses recipes above LV tier; this slice's single
/// macerator recipe is not).
pub const STEAM_MACERATOR_DURATION: u32 = MACERATOR_DURATION * 2;
/// Steam one macerator operation burns: [`MACERATOR_EUT`] a tick, times the
/// conversion rate, times the doubled duration.
pub const STEAM_MACERATOR_STEAM_PER_OPERATION: i32 =
    MACERATOR_EUT * STEAM_MACERATOR_CONVERSION * STEAM_MACERATOR_DURATION as i32;

/// The LP steam macerator's saved state: its steam tank and its progress.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SteamMacerator {
    /// Steam in the tank, 0 to [`STEAM_MACERATOR_TANK_MB`].
    pub steam_mb: i32,
    /// Ticks of the running operation done; 0 when idle.
    pub progress: u32,
}

impl SteamMacerator {
    /// A freshly placed steam macerator: an empty tank.
    #[cfg_attr(
        not(test),
        allow(
            dead_code,
            reason = "tested pure API; the glue moves steam through the engine's own handlers"
        )
    )]
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// One server tick, with whether the input slot holds a recipe's input:
    /// the tank pays [`MACERATOR_EUT`] times the conversion rate a tick, and
    /// the operation runs for [`STEAM_MACERATOR_DURATION`] ticks.
    pub fn tick(&mut self, has_recipe: bool) -> MaceratorStep {
        if !has_recipe {
            // No input that matches: the operation is gone, not merely waiting.
            self.progress = 0;
            return MaceratorStep::Idle;
        }
        let per_tick = MACERATOR_EUT * STEAM_MACERATOR_CONVERSION;
        if self.steam_mb < per_tick {
            return MaceratorStep::Idle;
        }
        self.steam_mb -= per_tick;
        self.progress += 1;
        if self.progress >= STEAM_MACERATOR_DURATION {
            self.progress = 0;
            return MaceratorStep::Finished;
        }
        MaceratorStep::Working
    }

    /// Put up to `amount` of steam in; what did not fit.
    #[cfg_attr(
        not(test),
        allow(
            dead_code,
            reason = "tested pure API; the glue moves steam through the engine's own handlers"
        )
    )]
    pub fn add_steam(&mut self, amount: i32) -> i32 {
        let room = (STEAM_MACERATOR_TANK_MB - self.steam_mb).max(0);
        let moved = amount.max(0).min(room);
        self.steam_mb += moved;
        amount - moved
    }

    /// Clamp the state back into its ranges, as a loaded NBT might need.
    #[must_use]
    pub fn clamped(mut self) -> Self {
        self.steam_mb = self.steam_mb.clamp(0, STEAM_MACERATOR_TANK_MB);
        self.progress = self.progress.min(STEAM_MACERATOR_DURATION);
        self
    }
}

// ---------------------------------------------------------------------------
// The LP steam alloy smelter
// ---------------------------------------------------------------------------

/// `SimpleSteamMachine.createSteamTank`: 16 buckets, `IO.IN` — the same tank
/// as the steam macerator's.
pub const STEAM_ALLOY_SMELTER_TANK_MB: i32 = 16_000;
/// `SimpleSteamMachine.getConversionRate` at low pressure: millibuckets of
/// steam one EU of the recipe's `EUt` turns into.
pub const STEAM_ALLOY_SMELTER_CONVERSION: i32 = 1;
/// `SimpleSteamMachine.recipeModifier`: a low-pressure machine doubles every
/// recipe's duration — the 200-tick bronze recipe runs 400 ticks here (and
/// the machine refuses recipes above LV tier; the bronze recipe is not).
pub const STEAM_ALLOY_SMELTER_DURATION: u32 = ALLOY_SMELTER_DURATION * 2;
/// Steam one alloy operation burns: [`ALLOY_SMELTER_EUT`] a tick, times the
/// conversion rate, times the doubled duration — 6,400 mB, two and a half
/// buckets of the tank per ingot quartet.
pub const STEAM_ALLOY_SMELTER_STEAM_PER_OPERATION: i32 =
    ALLOY_SMELTER_EUT * STEAM_ALLOY_SMELTER_CONVERSION * STEAM_ALLOY_SMELTER_DURATION as i32;

/// The LP steam alloy smelter's saved state: its steam tank and its progress.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SteamAlloySmelter {
    /// Steam in the tank, 0 to [`STEAM_ALLOY_SMELTER_TANK_MB`].
    pub steam_mb: i32,
    /// Ticks of the running operation done; 0 when idle.
    pub progress: u32,
}

impl SteamAlloySmelter {
    /// A freshly placed steam alloy smelter: an empty tank.
    #[cfg_attr(
        not(test),
        allow(
            dead_code,
            reason = "tested pure API; the glue moves steam through the engine's own handlers"
        )
    )]
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// One server tick, with whether the input slots hold a recipe's inputs:
    /// the tank pays [`ALLOY_SMELTER_EUT`] times the conversion rate a tick,
    /// and the operation runs for [`STEAM_ALLOY_SMELTER_DURATION`] ticks.
    pub fn tick(&mut self, has_recipe: bool) -> MaceratorStep {
        if !has_recipe {
            // No inputs that match: the operation is gone, not merely waiting.
            self.progress = 0;
            return MaceratorStep::Idle;
        }
        let per_tick = ALLOY_SMELTER_EUT * STEAM_ALLOY_SMELTER_CONVERSION;
        if self.steam_mb < per_tick {
            return MaceratorStep::Idle;
        }
        self.steam_mb -= per_tick;
        self.progress += 1;
        if self.progress >= STEAM_ALLOY_SMELTER_DURATION {
            self.progress = 0;
            return MaceratorStep::Finished;
        }
        MaceratorStep::Working
    }

    /// Put up to `amount` of steam in; what did not fit.
    #[cfg_attr(
        not(test),
        allow(
            dead_code,
            reason = "tested pure API; the glue moves steam through the engine's own handlers"
        )
    )]
    pub fn add_steam(&mut self, amount: i32) -> i32 {
        let room = (STEAM_ALLOY_SMELTER_TANK_MB - self.steam_mb).max(0);
        let moved = amount.max(0).min(room);
        self.steam_mb += moved;
        amount - moved
    }

    /// Clamp the state back into its ranges, as a loaded NBT might need.
    #[must_use]
    pub fn clamped(mut self) -> Self {
        self.steam_mb = self.steam_mb.clamp(0, STEAM_ALLOY_SMELTER_TANK_MB);
        self.progress = self.progress.min(STEAM_ALLOY_SMELTER_DURATION);
        self
    }
}

// ---------------------------------------------------------------------------
// The five simple steam machines — extractor, compressor, forge hammer,
// furnace and rock crusher
// ---------------------------------------------------------------------------

/// `SimpleSteamMachine.createSteamTank`: 16 buckets, `IO.IN` — the same tank
/// as the steam macerator's and the steam alloy smelter's.
pub const SIMPLE_STEAM_TANK_MB: i32 = 16_000;
/// `SimpleSteamMachine.getConversionRate` at low pressure: the same 1 mB/EU
/// as the other two steam machines'.
pub const SIMPLE_STEAM_CONVERSION: i32 = 1;
/// The longest doubled duration in any of the five tables — the extractor's
/// 400-tick default — what [`SimpleSteamMachine::clamped`] caps progress at.
pub const SIMPLE_STEAM_MAX_DURATION: u32 = 800;

/// The five simple steam machines' block ids — GTM's
/// `registerSimpleSteamMachines("steam_" + name, ...)` ids with the LP
/// prefix — the keys [`simple_steam_recipe`] matches its tables on, as each
/// machine runs its own recipe type.
pub const SIMPLE_STEAM_EXTRACTOR: &str = "gtceu:lp_steam_extractor";
pub const SIMPLE_STEAM_COMPRESSOR: &str = "gtceu:lp_steam_compressor";
pub const SIMPLE_STEAM_FORGE_HAMMER: &str = "gtceu:lp_steam_forge_hammer";
pub const SIMPLE_STEAM_FURNACE: &str = "gtceu:lp_steam_furnace";
pub const SIMPLE_STEAM_ROCK_CRUSHER: &str = "gtceu:lp_steam_rock_crusher";

// ---------------------------------------------------------------------------
// The LP steam pump — GTM carries no steam pump (its pumps are the electric
// `PumpMachine` and the primitive pump multiblock); the port grounds one in
// the electric pump's behaviour, in the `lp_steam` family
// ---------------------------------------------------------------------------

/// GTM's pump cache: `16 * BUCKET_VOLUME * max(1, tier)` — 16 buckets at tier
/// one. The port's pump keeps that size for its water tank, and the family's
/// 16-bucket steam tank for its input.
pub const PUMP_TANK_MB: i32 = 16_000;
/// `PumpMachine.getPumpingCycleLength` at LV: `max(20, PUMP_SPEED_BASE / 1)`
/// = 80 ticks, with one pump per cycle (`pumpsPerCycle` = 80 / 80).
pub const PUMP_CYCLE_TICKS: u32 = 80;
/// `PumpMachine.pumpCycle` spends `GTValues.V[LV] * 2` = 32 EU per pump
/// operation; the port's steam machines convert at 1 mB/EU
/// ([`SIMPLE_STEAM_CONVERSION`]), so one operation spends 32 mB of steam.
pub const PUMP_STEAM_PER_OPERATION: i32 = 32;
/// One source block is one bucket: GTM drains a source with
/// `Integer.MAX_VALUE` — 1000 mB — and sets the block to air
/// (`setBlockAndUpdate(pos, Blocks.AIR...)`).
pub const PUMP_WATER_PER_OPERATION: i32 = 1_000;

/// A recipe of the simple steam machines' tables, with the low-pressure
/// `recipeModifier`'s doubled duration and the 1 mB/EU conversion already
/// applied, as [`simple_steam_recipe`] does for every entry it carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SimpleSteamRecipe {
    /// The output's item id.
    pub output: &'static str,
    /// How many of the input the operation spends.
    pub input_count: u32,
    /// How many outputs the operation makes.
    pub output_count: u32,
    /// Ticks the doubled operation runs.
    pub duration: u32,
    /// Millibuckets of steam the tank pays a tick: the recipe's `EUt` times
    /// the conversion rate.
    pub mb_per_tick: i32,
}

/// The five simple steam machines' saved state: their steam tank and their
/// progress — the same shape as [`SteamMacerator`]'s and [`SteamAlloySmelter`]'s,
/// shared by all five because `registerSimpleSteamMachines` builds them from
/// the one `SimpleSteamMachine` class.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SimpleSteamMachine {
    /// Steam in the tank, 0 to [`SIMPLE_STEAM_TANK_MB`].
    pub steam_mb: i32,
    /// Ticks of the running operation done; 0 when idle.
    pub progress: u32,
}

impl SimpleSteamMachine {
    /// A freshly placed simple steam machine: an empty tank.
    #[cfg_attr(
        not(test),
        allow(
            dead_code,
            reason = "tested pure API; the glue moves steam through the engine's own handlers"
        )
    )]
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// One server tick, with the input's recipe if it has one: the tank pays
    /// the recipe's [`SimpleSteamRecipe::mb_per_tick`] a tick, and the
    /// operation runs for its doubled [`SimpleSteamRecipe::duration`].
    pub fn tick(&mut self, recipe: Option<&SimpleSteamRecipe>) -> MaceratorStep {
        let Some(recipe) = recipe else {
            // No input that matches: the operation is gone, not merely waiting.
            self.progress = 0;
            return MaceratorStep::Idle;
        };
        if self.steam_mb < recipe.mb_per_tick {
            return MaceratorStep::Idle;
        }
        self.steam_mb -= recipe.mb_per_tick;
        self.progress += 1;
        if self.progress >= recipe.duration {
            self.progress = 0;
            return MaceratorStep::Finished;
        }
        MaceratorStep::Working
    }

    /// Put up to `amount` of steam in; what did not fit.
    #[cfg_attr(
        not(test),
        allow(
            dead_code,
            reason = "tested pure API; the glue moves steam through the engine's own handlers"
        )
    )]
    pub fn add_steam(&mut self, amount: i32) -> i32 {
        let room = (SIMPLE_STEAM_TANK_MB - self.steam_mb).max(0);
        let moved = amount.max(0).min(room);
        self.steam_mb += moved;
        amount - moved
    }

    /// Clamp the state back into its ranges, as a loaded NBT might need.
    #[must_use]
    pub fn clamped(mut self) -> Self {
        self.steam_mb = self.steam_mb.clamp(0, SIMPLE_STEAM_TANK_MB);
        self.progress = self.progress.min(SIMPLE_STEAM_MAX_DURATION);
        self
    }
}

/// Build a [`SimpleSteamRecipe`] entry for the tables below, as the `Some`
/// they return: GTM's output, counts and duration, with the recipe's `EUt`
/// turned into millibuckets a tick by the low-pressure conversion rate.
macro_rules! simple_recipe {
    ($output:expr, $inputs:expr, $outputs:expr, $duration:expr, $eut:expr) => {
        SimpleSteamRecipe {
            output: $output,
            input_count: $inputs,
            output_count: $outputs,
            duration: $duration,
            mb_per_tick: $eut * SIMPLE_STEAM_CONVERSION,
        }
    };
}

/// The simple steam machines' recipe tables, from GTM 7.0.2 — every entry
/// the slice carries, with the low-pressure `recipeModifier`'s doubled
/// duration and the 1 mB/EU conversion applied:
///
/// - the extractor's, `VanillaStandardRecipes`' flower-to-dye and friends:
///   GTM registers no duration or `EUt`, so the type's `prepareBuilder`
///   default — 400 ticks at 2 EU a tick, doubled to 800 here — runs.
/// - the compressor's, `VanillaStandardRecipes.compressingRecipes`' vanilla
///   block recipes: 300 ticks at 2 EU a tick (200 for the snowball one),
///   doubled to 600 and 400. GTM's plate, block and raw-ore compressor
///   recipes need material items this slice does not carry, and
///   `stone_from_dust` and `ice_from_dust` need the stone and ice dusts.
/// - the forge hammer's: `VanillaStandardRecipes`' two vanilla entries (the
///   dripstone block and the hay block) plus `MaterialRecipeHandler`'s
///   `hammer_<mat>_to_plate` for the slice's two hammerable metals — three
///   ingots into two plates at EUt 16 and a duration of the material's mass
///   (`GTElements` iron 26 + 30 = 56 ticks; bronze has no element, so its
///   component average (118 + 3×63)/4 = 76 ticks), all doubled here. The
///   ore-forge hammer recipes still need the ore processing line's items
///   (the impure dusts).
/// - the furnace's and the rock crusher's tables are empty here: GTM
///   registers nothing to `FURNACE_RECIPES` at all — the type maps the
///   vanilla `RecipeType.SMELTING`, whose map the port does not carry — and
///   the rock crusher's 15 `MiscRecipeLoader` entries are `notConsumable` +
///   fluid-data stone recipes that do not fit an item-in, item-out model.
///
/// The lookup keys on the machine, as GTM's machines each run their own
/// recipe type: the furnace's and the rock crusher's empty tables match
/// nothing, and an input no table carries matches nothing.
///
/// The simple steam machines' recipe tables, from GTM 7.0.2 — every entry
/// the slice carries, with the low-pressure `recipeModifier`'s doubled
/// duration and the 1 mB/EU conversion applied. One source of truth: the
/// lookup and the JEI categories (src/jei.rs) both read this table, so a
/// recipe can never be listed without being runnable, or run without being
/// listed.
pub const SIMPLE_STEAM_RECIPES: &[(&str, &str, SimpleSteamRecipe)] = &[
    // -- the extractor: GTM's flower-to-dye recipes, all at the type's
    // 400-tick, 2-EU default, doubled to 800 ticks and 2 mB a tick -----
    (
        SIMPLE_STEAM_EXTRACTOR,
        "minecraft:poppy",
        simple_recipe!("minecraft:red_dye", 1, 2, 800, 2),
    ),
    (
        SIMPLE_STEAM_EXTRACTOR,
        "minecraft:blue_orchid",
        simple_recipe!("minecraft:light_blue_dye", 1, 2, 800, 2),
    ),
    (
        SIMPLE_STEAM_EXTRACTOR,
        "minecraft:allium",
        simple_recipe!("minecraft:magenta_dye", 1, 2, 800, 2),
    ),
    (
        SIMPLE_STEAM_EXTRACTOR,
        "minecraft:azure_bluet",
        simple_recipe!("minecraft:light_gray_dye", 1, 1, 800, 2),
    ),
    (
        SIMPLE_STEAM_EXTRACTOR,
        "minecraft:red_tulip",
        simple_recipe!("minecraft:red_dye", 1, 2, 800, 2),
    ),
    (
        SIMPLE_STEAM_EXTRACTOR,
        "minecraft:orange_tulip",
        simple_recipe!("minecraft:orange_dye", 1, 2, 800, 2),
    ),
    (
        SIMPLE_STEAM_EXTRACTOR,
        "minecraft:white_tulip",
        simple_recipe!("minecraft:light_gray_dye", 1, 2, 800, 2),
    ),
    (
        SIMPLE_STEAM_EXTRACTOR,
        "minecraft:pink_tulip",
        simple_recipe!("minecraft:pink_dye", 1, 1, 800, 2),
    ),
    (
        SIMPLE_STEAM_EXTRACTOR,
        "minecraft:oxeye_daisy",
        simple_recipe!("minecraft:light_gray_dye", 1, 2, 800, 2),
    ),
    (
        SIMPLE_STEAM_EXTRACTOR,
        "minecraft:dandelion",
        simple_recipe!("minecraft:yellow_dye", 1, 2, 800, 2),
    ),
    (
        SIMPLE_STEAM_EXTRACTOR,
        "minecraft:cornflower",
        simple_recipe!("minecraft:blue_dye", 1, 2, 800, 2),
    ),
    (
        SIMPLE_STEAM_EXTRACTOR,
        "minecraft:lily_of_the_valley",
        simple_recipe!("minecraft:white_dye", 1, 2, 800, 2),
    ),
    (
        SIMPLE_STEAM_EXTRACTOR,
        "minecraft:wither_rose",
        simple_recipe!("minecraft:black_dye", 1, 2, 800, 2),
    ),
    (
        SIMPLE_STEAM_EXTRACTOR,
        "minecraft:sunflower",
        simple_recipe!("minecraft:yellow_dye", 1, 3, 800, 2),
    ),
    (
        SIMPLE_STEAM_EXTRACTOR,
        "minecraft:lilac",
        simple_recipe!("minecraft:magenta_dye", 1, 3, 800, 2),
    ),
    (
        SIMPLE_STEAM_EXTRACTOR,
        "minecraft:rose_bush",
        simple_recipe!("minecraft:red_dye", 1, 3, 800, 2),
    ),
    (
        SIMPLE_STEAM_EXTRACTOR,
        "minecraft:peony",
        simple_recipe!("minecraft:pink_dye", 1, 3, 800, 2),
    ),
    (
        SIMPLE_STEAM_EXTRACTOR,
        "minecraft:beetroot",
        simple_recipe!("minecraft:red_dye", 1, 2, 800, 2),
    ),
    (
        SIMPLE_STEAM_EXTRACTOR,
        "minecraft:torchflower",
        simple_recipe!("minecraft:orange_dye", 1, 2, 800, 2),
    ),
    (
        SIMPLE_STEAM_EXTRACTOR,
        "minecraft:pitcher_plant",
        simple_recipe!("minecraft:cyan_dye", 1, 3, 800, 2),
    ),
    (
        SIMPLE_STEAM_EXTRACTOR,
        "minecraft:pink_petals",
        simple_recipe!("minecraft:pink_dye", 1, 2, 800, 2),
    ),
    (
        SIMPLE_STEAM_EXTRACTOR,
        "minecraft:sea_pickle",
        simple_recipe!("minecraft:lime_dye", 1, 2, 800, 2),
    ),
    (
        SIMPLE_STEAM_EXTRACTOR,
        "minecraft:bone_meal",
        simple_recipe!("minecraft:white_dye", 1, 1, 800, 2),
    ),
    (
        SIMPLE_STEAM_EXTRACTOR,
        "minecraft:lapis_lazuli",
        simple_recipe!("minecraft:blue_dye", 1, 1, 800, 2),
    ),
    (
        SIMPLE_STEAM_EXTRACTOR,
        "minecraft:ink_sac",
        simple_recipe!("minecraft:black_dye", 1, 1, 800, 2),
    ),
    // -- the compressor: GTM's vanilla compressing recipes, 300 ticks at
    // 2 EU a tick (the snowball one 200), doubled to 600 and 400 -------
    (
        SIMPLE_STEAM_COMPRESSOR,
        "minecraft:sand",
        simple_recipe!("minecraft:sandstone", 4, 1, 600, 2),
    ),
    (
        SIMPLE_STEAM_COMPRESSOR,
        "minecraft:red_sand",
        simple_recipe!("minecraft:red_sandstone", 4, 1, 600, 2),
    ),
    (
        SIMPLE_STEAM_COMPRESSOR,
        "minecraft:brick",
        simple_recipe!("minecraft:bricks", 4, 1, 600, 2),
    ),
    (
        SIMPLE_STEAM_COMPRESSOR,
        "minecraft:nether_brick",
        simple_recipe!("minecraft:nether_bricks", 4, 1, 600, 2),
    ),
    (
        SIMPLE_STEAM_COMPRESSOR,
        "minecraft:snow_block",
        simple_recipe!("minecraft:ice", 1, 1, 600, 2),
    ),
    (
        SIMPLE_STEAM_COMPRESSOR,
        "minecraft:clay_ball",
        simple_recipe!("minecraft:clay", 4, 1, 600, 2),
    ),
    (
        SIMPLE_STEAM_COMPRESSOR,
        "minecraft:snowball",
        simple_recipe!("minecraft:snow_block", 4, 1, 400, 2),
    ),
    (
        SIMPLE_STEAM_COMPRESSOR,
        "minecraft:glowstone_dust",
        simple_recipe!("minecraft:glowstone", 4, 1, 600, 2),
    ),
    (
        SIMPLE_STEAM_COMPRESSOR,
        "minecraft:ice",
        simple_recipe!("minecraft:packed_ice", 9, 1, 600, 2),
    ),
    (
        SIMPLE_STEAM_COMPRESSOR,
        "minecraft:packed_ice",
        simple_recipe!("minecraft:blue_ice", 9, 1, 600, 2),
    ),
    (
        SIMPLE_STEAM_COMPRESSOR,
        "minecraft:pointed_dripstone",
        simple_recipe!("minecraft:dripstone_block", 4, 1, 600, 2),
    ),
    // -- the forge hammer: GTM's two vanilla entries, doubled -----------
    (
        SIMPLE_STEAM_FORGE_HAMMER,
        "minecraft:dripstone_block",
        simple_recipe!("minecraft:pointed_dripstone", 1, 4, 600, 2),
    ),
    (
        SIMPLE_STEAM_FORGE_HAMMER,
        "minecraft:hay_block",
        simple_recipe!("minecraft:wheat", 1, 9, 400, 2),
    ),
    // -- the forge hammer's ores: OreRecipeHandler's
    // hammer_<mat>_ore_to_crushed_ore, 10 ticks at EUt 16 with the
    // material's oreMultiplier outputs, doubled -------------------------
    (
        SIMPLE_STEAM_FORGE_HAMMER,
        "gtceu:iron_ore",
        simple_recipe!("gtceu:crushed_iron_ore", 1, 1, 20, 16),
    ),
    (
        SIMPLE_STEAM_FORGE_HAMMER,
        "gtceu:deepslate_iron_ore",
        simple_recipe!("gtceu:crushed_iron_ore", 1, 1, 20, 16),
    ),
    (
        SIMPLE_STEAM_FORGE_HAMMER,
        "minecraft:iron_ore",
        simple_recipe!("gtceu:crushed_iron_ore", 1, 1, 20, 16),
    ),
    (
        SIMPLE_STEAM_FORGE_HAMMER,
        "gtceu:deepslate_copper_ore",
        simple_recipe!("gtceu:crushed_copper_ore", 1, 1, 20, 16),
    ),
    (
        SIMPLE_STEAM_FORGE_HAMMER,
        "minecraft:copper_ore",
        simple_recipe!("gtceu:crushed_copper_ore", 1, 1, 20, 16),
    ),
    (
        SIMPLE_STEAM_FORGE_HAMMER,
        "minecraft:deepslate_copper_ore",
        simple_recipe!("gtceu:crushed_copper_ore", 1, 1, 20, 16),
    ),
    (
        SIMPLE_STEAM_FORGE_HAMMER,
        "gtceu:deepslate_chalcopyrite_ore",
        simple_recipe!("gtceu:crushed_chalcopyrite_ore", 1, 1, 20, 16),
    ),
    (
        SIMPLE_STEAM_FORGE_HAMMER,
        "gtceu:deepslate_pyrite_ore",
        simple_recipe!("gtceu:crushed_pyrite_ore", 1, 1, 20, 16),
    ),
    (
        SIMPLE_STEAM_FORGE_HAMMER,
        "gtceu:tin_ore",
        simple_recipe!("gtceu:crushed_tin_ore", 1, 1, 20, 16),
    ),
    // `ore(2, 1)`: cassiterite's hammer output is two crushed ores.
    (
        SIMPLE_STEAM_FORGE_HAMMER,
        "gtceu:cassiterite_ore",
        simple_recipe!("gtceu:crushed_cassiterite_ore", 1, 2, 20, 16),
    ),
    // -- the forge hammer's plates: MaterialRecipeHandler's
    // hammer_<mat>_to_plate, 3 ingots into 2 plates at EUt 16 and the
    // material's mass in ticks, doubled ------------------------------
    (
        SIMPLE_STEAM_FORGE_HAMMER,
        "gtceu:iron_ingot",
        simple_recipe!("gtceu:iron_plate", 3, 2, 112, 16),
    ),
    (
        SIMPLE_STEAM_FORGE_HAMMER,
        "gtceu:bronze_ingot",
        simple_recipe!("gtceu:bronze_plate", 3, 2, 152, 16),
    ),
    // The furnace's and the rock crusher's tables are empty, as the docs
    // above say; their inputs match nothing.
];

/// The simple steam machines' lookup: the machine's and input's entry, or
/// None — the furnace's and the rock crusher's empty tables match nothing,
/// and an input no table carries matches nothing.
#[must_use]
pub fn simple_steam_recipe(machine: &str, input: &str) -> Option<SimpleSteamRecipe> {
    SIMPLE_STEAM_RECIPES
        .iter()
        .find(|(m, i, _)| *m == machine && *i == input)
        .map(|(_, _, recipe)| *recipe)
}

/// The one ore this slice carried before the vein increment, as the block the
/// jar registers.
pub const IRON_ORE: &str = "gtceu:iron_ore";
/// The vanilla block of the same ore: `c:ores/iron` holds both upstream.
pub const VANILLA_IRON_ORE: &str = "minecraft:iron_ore";
/// `TagPrefix.crushed.idPattern("crushed_%s_ore")` for iron.
pub const CRUSHED_IRON_ORE: &str = "gtceu:crushed_iron_ore";

/// The macerator's ore table: `OreRecipeHandler.processOre`'s
/// `macerate_<prefix><mat>_ore_to_crushed_ore`, EUt 2 over 400 ticks, output
/// count `oreMultiplier * 2 * oreTypeMultiplier`. None of the slice's ores is
/// a `doubleDrops` type, so the multiplier rides on the material alone:
/// cassiterite's `ore(2, 1)` quadruples where every other ore doubles. Each
/// entry is (input ore id, crushed output id, output count). The engine's own
/// worldgen raises vanilla copper and iron ores, and `c:ores/iron` holds the
/// GT and vanilla iron blocks side by side upstream, so their mappings ride
/// here the way [`VANILLA_IRON_ORE`] always has; the engine registers no tin
/// ore, so none maps.
pub const MACERATOR_ORES: &[(&str, &str, u32)] = &[
    (IRON_ORE, CRUSHED_IRON_ORE, MACERATOR_CRUSHED),
    (VANILLA_IRON_ORE, CRUSHED_IRON_ORE, MACERATOR_CRUSHED),
    (
        "gtceu:deepslate_iron_ore",
        CRUSHED_IRON_ORE,
        MACERATOR_CRUSHED,
    ),
    (
        "gtceu:deepslate_copper_ore",
        "gtceu:crushed_copper_ore",
        MACERATOR_CRUSHED,
    ),
    (
        "minecraft:copper_ore",
        "gtceu:crushed_copper_ore",
        MACERATOR_CRUSHED,
    ),
    (
        "minecraft:deepslate_copper_ore",
        "gtceu:crushed_copper_ore",
        MACERATOR_CRUSHED,
    ),
    (
        "gtceu:deepslate_chalcopyrite_ore",
        "gtceu:crushed_chalcopyrite_ore",
        MACERATOR_CRUSHED,
    ),
    (
        "gtceu:deepslate_pyrite_ore",
        "gtceu:crushed_pyrite_ore",
        MACERATOR_CRUSHED,
    ),
    ("gtceu:tin_ore", "gtceu:crushed_tin_ore", MACERATOR_CRUSHED),
    // `ore(2, 1)`: cassiterite carries two ingots' worth of tin, so its ore
    // crushes to four.
    ("gtceu:cassiterite_ore", "gtceu:crushed_cassiterite_ore", 4),
];

/// What one [`Boiler::tick`] did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BoilerStep {
    /// Steam that went into the tank this tick.
    pub steam_made: i32,
    /// Whether the water drain of a steam step happened.
    pub water_drained: bool,
    /// Steam vented because the tank was full.
    pub vented_mb: i32,
    /// The dry-boil explosion fired: the block is gone.
    pub exploded: bool,
    /// The temperature moved this tick.
    pub temperature_changed: bool,
}

/// The LP steam solid boiler's saved state.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Boiler {
    /// `currentTemperature`, 0 to [`MAX_TEMPERATURE`].
    pub temperature: u32,
    /// Ticks of burning left in the loaded fuel.
    pub burn: u32,
    /// The whole burn this fuel gave, for a progress bar.
    pub burn_total: u32,
    /// Water in the input tank.
    pub water_mb: i32,
    /// Steam in the output tank.
    pub steam_mb: i32,
    /// The machine's own tick counter, upstream's `getOffsetTimer()`.
    pub ticks: u32,
    /// Ticks left before the next cooling step.
    pub cooldown: u32,
    /// Upstream's `hasNoWater`: a steam step found the tank dry.
    pub dry: bool,
}

impl Boiler {
    /// A freshly placed boiler: empty, cold.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether the boiler is burning fuel now.
    #[must_use]
    pub fn burning(&self) -> bool {
        self.burn > 0
    }

    /// Load one fuel that burns for `burn_ticks`, as `RecipeLogic.setupRecipe`
    /// does: false while another is burning or the fuel is empty.
    ///
    /// [`burn_ticks_for`] turns a vanilla smelting time into the boiler's.
    pub fn ignite(&mut self, burn_ticks: u32) -> bool {
        if self.burn > 0 || burn_ticks == 0 {
            return false;
        }
        self.burn = burn_ticks;
        self.burn_total = burn_ticks;
        // SteamBoilerMachine.onWorking: a working boiler is at least 1 degree.
        self.temperature = self.temperature.max(1);
        self.cooldown = 0;
        true
    }

    /// One server tick.
    pub fn tick(&mut self) -> BoilerStep {
        let mut step = BoilerStep::default();
        self.ticks = self.ticks.wrapping_add(1);
        let burning = self.burning();
        let before = self.temperature;
        if burning {
            // `getOffsetTimer() % 24 == 0` at low pressure (:174-182).
            if self.ticks.is_multiple_of(HEAT_INTERVAL) && self.temperature < MAX_TEMPERATURE {
                self.temperature += 1;
            }
        } else if self.cooldown > 0 {
            self.cooldown -= 1;
        } else if self.temperature > 0 {
            self.temperature = self.temperature.saturating_sub(COOLDOWN_RATE);
            self.cooldown = COOLDOWN_INTERVAL;
        }
        step.temperature_changed = self.temperature != before;

        if self.ticks.is_multiple_of(STEAM_INTERVAL) {
            if self.temperature >= MIN_STEAM_TEMPERATURE {
                let fill = steam_per_step(self.temperature);
                let drained = self.water_mb >= 1;
                if drained {
                    self.water_mb -= 1;
                    step.water_drained = true;
                    let room = self.steam_room();
                    step.steam_made = fill.min(room);
                    self.steam_mb += step.steam_made;
                    if step.steam_made == 0 {
                        // A full tank is vented rather than filled (:227).
                        step.vented_mb = VENT_MB;
                    }
                }
                if self.dry && drained {
                    // `hasNoWater && hasDrainedWater`: the boiler explodes (:202-206)
                    // and `doExplosion` takes the block away first.
                    step.exploded = true;
                    *self = Self::new();
                    return step;
                }
                self.dry = !drained;
            } else {
                self.dry = false;
            }
        }

        if burning {
            self.burn -= 1;
            if self.burn == 0 {
                // `SteamBoilerMachine.afterWorking`: the cooldown starts with the end
                // of a burn.
                self.cooldown = COOLDOWN_INTERVAL;
            }
        }
        step
    }

    /// Take up to `amount` of steam out of the tank; what came out.
    #[cfg_attr(
        not(test),
        allow(
            dead_code,
            reason = "tested pure API; the glue moves fluids and energy through the engine's own handlers"
        )
    )]
    pub fn take_steam(&mut self, amount: i32) -> i32 {
        let taken = self.steam_mb.min(amount.max(0));
        self.steam_mb -= taken;
        taken
    }

    /// Put up to `amount` of water in; what did not fit.
    #[cfg_attr(
        not(test),
        allow(
            dead_code,
            reason = "tested pure API; the glue moves fluids and energy through the engine's own handlers"
        )
    )]
    pub fn add_water(&mut self, amount: i32) -> i32 {
        let room = (WATER_TANK_MB - self.water_mb).max(0);
        let taken = amount.max(0).min(room);
        self.water_mb += taken;
        amount.max(0) - taken
    }

    /// Free room in the steam tank.
    #[cfg_attr(
        not(test),
        allow(
            dead_code,
            reason = "tested pure API; the glue moves fluids and energy through the engine's own handlers"
        )
    )]
    #[must_use]
    pub fn steam_room(&self) -> i32 {
        (STEAM_TANK_MB - self.steam_mb).max(0)
    }

    /// Bring saved fields into range, for a block entity read from a save.
    #[must_use]
    pub fn clamped(mut self) -> Self {
        self.temperature = self.temperature.min(MAX_TEMPERATURE);
        self.water_mb = self.water_mb.clamp(0, WATER_TANK_MB);
        self.steam_mb = self.steam_mb.clamp(0, STEAM_TANK_MB);
        self.burn = self.burn.min(self.burn_total);
        self
    }
}

/// What one [`Turbine::tick`] did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TurbineStep {
    /// An operation started this tick.
    pub started: bool,
    /// EU added to the buffer this tick.
    pub energy_made: i32,
    /// The operation finished: its distilled water is out.
    pub finished: bool,
}

/// The LV steam turbine's saved state.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Turbine {
    /// Steam in the input tank.
    pub steam_mb: i32,
    /// Energy in the buffer, 0 to [`TURBINE_CAPACITY`].
    pub energy: i32,
    /// Ticks of the running operation done; 0 when idle.
    pub progress: u32,
    /// Distilled water in the output tank.
    pub water_mb: i32,
}

impl Turbine {
    /// A freshly placed turbine: empty.
    #[cfg_attr(
        not(test),
        allow(
            dead_code,
            reason = "tested pure API; the glue moves fluids and energy through the engine's own handlers"
        )
    )]
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether an operation is running.
    #[must_use]
    pub fn running(&self) -> bool {
        self.progress > 0
    }

    /// One server tick.
    pub fn tick(&mut self) -> TurbineStep {
        let mut step = TurbineStep::default();
        if self.progress == 0 {
            // The fuel recipe needs its whole 640 mB and room for its water, and
            // the first tick's EU must fit before the operation starts at all.
            if self.steam_mb < TURBINE_STEAM_PER_OPERATION
                || self.water_mb + TURBINE_DISTILLED_WATER_MB > TURBINE_OUTPUT_TANK_MB
                || self.energy_room() < TURBINE_EU_PER_TICK
            {
                return step;
            }
            self.steam_mb -= TURBINE_STEAM_PER_OPERATION;
            self.progress = 1;
            step.started = true;
        } else if self.energy_room() < TURBINE_EU_PER_TICK {
            // A full buffer holds the operation where it is: its EU cannot be voided.
            return step;
        } else {
            self.progress += 1;
        }
        self.energy += TURBINE_EU_PER_TICK;
        step.energy_made = TURBINE_EU_PER_TICK;
        if self.progress >= TURBINE_DURATION {
            self.progress = 0;
            step.finished = true;
            let room = (TURBINE_OUTPUT_TANK_MB - self.water_mb).max(0);
            self.water_mb += TURBINE_DISTILLED_WATER_MB.min(room);
        }
        step
    }

    /// Take up to `amount` of energy out of the buffer; what came out.
    #[cfg_attr(
        not(test),
        allow(
            dead_code,
            reason = "tested pure API; the glue moves fluids and energy through the engine's own handlers"
        )
    )]
    pub fn take_energy(&mut self, amount: i32) -> i32 {
        let taken = self.energy.min(amount.max(0));
        self.energy -= taken;
        taken
    }

    /// Put up to `amount` of steam in; what did not fit.
    #[cfg_attr(
        not(test),
        allow(
            dead_code,
            reason = "tested pure API; the glue moves fluids and energy through the engine's own handlers"
        )
    )]
    pub fn add_steam(&mut self, amount: i32) -> i32 {
        let room = self.steam_room();
        let taken = amount.max(0).min(room);
        self.steam_mb += taken;
        amount.max(0) - taken
    }

    /// Free room in the steam tank.
    #[must_use]
    pub fn steam_room(&self) -> i32 {
        (TURBINE_STEAM_TANK_MB - self.steam_mb).max(0)
    }

    /// Free room in the energy buffer.
    #[must_use]
    pub fn energy_room(&self) -> i32 {
        (TURBINE_CAPACITY - self.energy).max(0)
    }

    /// Bring saved fields into range.
    #[must_use]
    pub fn clamped(mut self) -> Self {
        self.steam_mb = self.steam_mb.clamp(0, TURBINE_STEAM_TANK_MB);
        self.energy = self.energy.clamp(0, TURBINE_CAPACITY);
        self.water_mb = self.water_mb.clamp(0, TURBINE_OUTPUT_TANK_MB);
        self.progress = self.progress.min(TURBINE_DURATION + 1);
        self
    }
}

/// What one [`Macerator::tick`] (or [`Mixer::tick`]) did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum MaceratorStep {
    /// No recipe, or no energy: nothing moved.
    #[default]
    Idle,
    /// One tick of the operation done.
    Working,
    /// The operation finished this tick: consume the input, emit the output.
    Finished,
}

/// The LV macerator's saved state.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Macerator {
    /// Energy in the buffer, 0 to [`MACERATOR_CAPACITY`].
    pub energy: i32,
    /// Ticks of the running operation done; 0 when idle.
    pub progress: u32,
}

impl Macerator {
    /// A freshly placed macerator: empty.
    #[cfg_attr(
        not(test),
        allow(
            dead_code,
            reason = "tested pure API; the glue moves fluids and energy through the engine's own handlers"
        )
    )]
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// One server tick, with whether the input slot holds a recipe's input.
    pub fn tick(&mut self, has_recipe: bool) -> MaceratorStep {
        if !has_recipe {
            // No input that matches: the operation is gone, not merely waiting.
            self.progress = 0;
            return MaceratorStep::Idle;
        }
        if self.energy < MACERATOR_EUT {
            return MaceratorStep::Idle;
        }
        self.energy -= MACERATOR_EUT;
        self.progress += 1;
        if self.progress >= MACERATOR_DURATION {
            self.progress = 0;
            return MaceratorStep::Finished;
        }
        MaceratorStep::Working
    }

    /// Put up to `amount` of energy in; what did not fit.
    #[cfg_attr(
        not(test),
        allow(
            dead_code,
            reason = "tested pure API; the glue moves fluids and energy through the engine's own handlers"
        )
    )]
    pub fn add_energy(&mut self, amount: i32) -> i32 {
        let room = self.energy_room();
        let taken = amount.max(0).min(room);
        self.energy += taken;
        amount.max(0) - taken
    }

    /// Free room in the buffer.
    #[cfg_attr(
        not(test),
        allow(
            dead_code,
            reason = "tested pure API; the glue moves fluids and energy through the engine's own handlers"
        )
    )]
    #[must_use]
    pub fn energy_room(&self) -> i32 {
        (MACERATOR_CAPACITY - self.energy).max(0)
    }

    /// Bring saved fields into range.
    #[must_use]
    pub fn clamped(mut self) -> Self {
        self.energy = self.energy.clamp(0, MACERATOR_CAPACITY);
        self.progress = self.progress.min(MACERATOR_DURATION);
        self
    }
}

/// The LV mixer's saved state: the same two fields as the macerator's, on the
/// bronze recipe's own voltage and duration.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Mixer {
    /// Energy in the buffer, 0 to [`MIXER_CAPACITY`].
    pub energy: i32,
    /// Ticks of the running operation done; 0 when idle.
    pub progress: u32,
}

impl Mixer {
    /// A freshly placed mixer: empty.
    #[cfg_attr(
        not(test),
        allow(
            dead_code,
            reason = "tested pure API; the glue moves energy through the engine's own handlers"
        )
    )]
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// One server tick, with whether the input slots hold a recipe's inputs.
    pub fn tick(&mut self, has_recipe: bool) -> MaceratorStep {
        if !has_recipe {
            // No inputs that match: the operation is gone, not merely waiting.
            self.progress = 0;
            return MaceratorStep::Idle;
        }
        if self.energy < MIXER_EUT {
            return MaceratorStep::Idle;
        }
        self.energy -= MIXER_EUT;
        self.progress += 1;
        if self.progress >= MIXER_DURATION {
            self.progress = 0;
            return MaceratorStep::Finished;
        }
        MaceratorStep::Working
    }

    /// Put up to `amount` of energy in; what did not fit.
    #[cfg_attr(
        not(test),
        allow(
            dead_code,
            reason = "tested pure API; the glue moves energy through the engine's own handlers"
        )
    )]
    pub fn add_energy(&mut self, amount: i32) -> i32 {
        let room = self.energy_room();
        let taken = amount.max(0).min(room);
        self.energy += taken;
        amount.max(0) - taken
    }

    /// Free room in the buffer.
    #[cfg_attr(
        not(test),
        allow(
            dead_code,
            reason = "tested pure API; the glue moves energy through the engine's own handlers"
        )
    )]
    #[must_use]
    pub fn energy_room(&self) -> i32 {
        (MIXER_CAPACITY - self.energy).max(0)
    }

    /// Bring saved fields into range.
    #[must_use]
    pub fn clamped(mut self) -> Self {
        self.energy = self.energy.clamp(0, MIXER_CAPACITY);
        self.progress = self.progress.min(MIXER_DURATION);
        self
    }
}

/// The small boiler's burn for a fuel with this vanilla smelting time.
#[must_use]
pub fn burn_ticks_for(smelting_ticks: u32) -> u32 {
    smelting_ticks.saturating_mul(BURN_MULTIPLIER)
}

/// The steam one steam step at `temperature` makes.
#[must_use]
pub fn steam_per_step(temperature: u32) -> i32 {
    // `(int) (base * ((float) temperature / max) / 2)` — the same single cast.
    (BASE_STEAM_OUTPUT as f32 * (temperature.min(MAX_TEMPERATURE) as f32 / MAX_TEMPERATURE as f32)
        / 2.0) as i32
}

/// The macerator's output for an input item id — the crushed ore's id and
/// this recipe's output count — from [`MACERATOR_ORES`], the table this slice
/// carries. GTM 7.0.2 gives the macerator no metal-dust recipe at all — the
/// dusts it makes are stone, quartz sand, cocoa and wood dusts
/// (`VanillaStandardRecipes`), none of which the slice carries as items, and
/// a metal dust is born from a mortar's grind, the mixer, or the crushing line
/// rather than from smashing an ingot (pre-7.x GTCE's behaviour). Within the
/// slice the ore family is therefore all this machine does; the crushed ore
/// itself ends here too, its GTM continuation (impure dusts, washing, the EBF)
/// needing items the slice does not declare.
#[must_use]
pub fn macerator_output(input: &str) -> Option<(&'static str, u32)> {
    MACERATOR_ORES
        .iter()
        .find(|(ore, _, _)| *ore == input)
        .map(|(_, output, count)| (*output, *count))
}

/// The mixer's output for a pair of dust counts, from the recipe table this
/// slice carries: the bronze recipe — `MixerRecipes`' `bronze`, three copper
/// dust and one tin dust for four bronze dust — and nothing else. Counts past
/// the recipe's are fine; the operation spends only what it needs.
#[must_use]
pub fn mixer_output(copper_dust: u32, tin_dust: u32) -> Option<&'static str> {
    if copper_dust >= MIXER_COPPER_DUST && tin_dust >= MIXER_TIN_DUST {
        Some(BRONZE_DUST_ITEM)
    } else {
        None
    }
}

/// The alloy smelter's output for the copper and tin its input slots hold
/// between them: GTM's bronze recipe, 3 copper + 1 tin → 4 bronze ingots, in
/// any of the four input-form variants the loader registers.
#[must_use]
pub fn alloy_smelter_output(copper: u32, tin: u32) -> Option<&'static str> {
    if copper >= ALLOY_SMELTER_COPPER && tin >= ALLOY_SMELTER_TIN {
        Some(BRONZE_INGOT_ITEM)
    } else {
        None
    }
}

/// Move up to `max` steam from a boiler's tank into a turbine's; what moved.
#[cfg_attr(
    not(test),
    allow(
        dead_code,
        reason = "tested pure API; the glue lets the engine move it"
    )
)]
pub fn move_steam(from: &mut Boiler, to: &mut Turbine, max: i32) -> i32 {
    let moved = from.steam_mb.min(max.max(0)).min(to.steam_room()).max(0);
    from.steam_mb -= moved;
    to.steam_mb += moved;
    moved
}

/// Move up to `max` energy from a turbine's buffer into a macerator's.
#[cfg_attr(
    not(test),
    allow(
        dead_code,
        reason = "tested pure API; the glue lets the engine move it"
    )
)]
pub fn move_energy(from: &mut Turbine, to: &mut Macerator, max: i32) -> i32 {
    let moved = from.energy.min(max.max(0)).min(to.energy_room()).max(0);
    from.energy -= moved;
    to.energy += moved;
    moved
}

// ---------------------------------------------------------------------------
// The fluid pipes
// ---------------------------------------------------------------------------

/// GTM's `FluidPipeBlockEntity.FREQUENCY`: a pipe exports every 5 ticks —
/// four times a second, a large amount at a time, not a trickle.
pub const PIPE_FREQUENCY: i32 = 5;

/// The two bronze pipes the port carries. GTM's bronze carries
/// `fluidPipeProperties(1696, 20, true)` — a base throughput of 20 mB a tick —
/// and a size multiplies it (`FluidPipeType`: SMALL ×2, NORMAL ×6), while the
/// pipe's tank is `getCapacityPerTank() = throughput * 20`.
pub const PIPE_SMALL_THROUGHPUT: i32 = 20 * 2;
pub const PIPE_NORMAL_THROUGHPUT: i32 = 20 * 6;
pub const PIPE_SMALL_CAPACITY: i32 = PIPE_SMALL_THROUGHPUT * 20;
pub const PIPE_NORMAL_CAPACITY: i32 = PIPE_NORMAL_THROUGHPUT * 20;

/// One export pass of a fluid pipe, GTM's
/// `FluidPipeBlockEntity.distributeFluid`: the pipe gives out at most **half
/// its capacity** per pass, split over the candidates in proportion to the
/// room each has, the face it last received from skipped. `rooms` pairs each
/// candidate face with the room it has; the result pairs each face with the
/// amount to send it, in the order GTM executes them. A transaction scaled to
/// zero still tries 1 mB while the pipe holds fluid, and an emptied pipe ends
/// the pass — GTM's anti-dupe guard.
#[cfg_attr(
    not(test),
    allow(
        dead_code,
        reason = "tested pure API; the glue lets the engine move it"
    )
)]
pub fn pipe_distribution(
    amount: i32,
    capacity: i32,
    received: Option<usize>,
    rooms: &[(usize, i32)],
) -> Vec<(usize, i32)> {
    // GTM builds one transaction per candidate: what a simulate-fill of the
    // candidate would take, capped by what the pipe holds.
    let transactions: Vec<(usize, i32)> = rooms
        .iter()
        .filter(|(face, _)| Some(*face) != received)
        .filter(|(_, room)| *room > 0)
        .map(|(face, room)| (*face, (*room).min(amount)))
        .collect();
    let available: i32 = transactions.iter().map(|(_, filled)| filled).sum();
    if available <= 0 {
        return Vec::new();
    }
    // How much of this fluid is available for distribution: half the pipe's
    // capacity, or all it holds, whichever is less.
    let max_amount = (capacity / 2).min(amount);
    let mut out = Vec::new();
    let mut left = amount;
    for (face, filled) in &transactions {
        let mut share = *filled;
        if available > max_amount {
            // Distribute based on percentage available space at destination.
            share = (filled * max_amount / available).max(0);
        }
        if share == 0 {
            if left <= 0 {
                // No more stored fluid: stop, as GTM's dupe guard does.
                break;
            }
            // The percent was not enough to give at least 1: try 1.
            share = 1;
        }
        let send = share.min(left);
        if send <= 0 {
            break;
        }
        left -= send;
        out.push((*face, send));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A boiler with water and one coal's worth of burning.
    fn lit_boiler() -> Boiler {
        let mut boiler = Boiler {
            water_mb: 1_000,
            ..Boiler::new()
        };
        assert!(boiler.ignite(burn_ticks_for(1_600)));
        boiler
    }

    #[test]
    fn a_fresh_boiler_is_cold_and_empty_with_upstream_tanks() {
        let boiler = Boiler::new();
        assert_eq!(boiler.temperature, 0);
        assert_eq!(boiler.water_mb, 0);
        assert_eq!(boiler.steam_mb, 0);
        assert!(!boiler.burning());
        assert_eq!((WATER_TANK_MB, STEAM_TANK_MB), (16_000, 16_000));
        assert_eq!(MAX_TEMPERATURE, 500);
    }

    #[test]
    fn one_coal_burns_for_twelve_times_its_smelting_time() {
        // SmallBoilerLogic.modifyBurnTime: 1600 * 12.
        assert_eq!(burn_ticks_for(1_600), 19_200);
        assert_eq!(burn_ticks_for(0), 0);
        assert_eq!(burn_ticks_for(200), 2_400);
    }

    #[test]
    fn a_boiler_already_burning_takes_no_second_fuel() {
        let mut boiler = lit_boiler();
        assert!(!boiler.ignite(1_600));
        assert_eq!(boiler.burn, 19_200);
        assert_eq!(boiler.burn_total, 19_200);
    }

    #[test]
    fn the_first_burning_tick_lifts_the_temperature_to_one_degree() {
        // SteamBoilerMachine.onWorking: `Math.max(1, currentTemperature)`.
        let boiler = lit_boiler();
        assert_eq!(boiler.temperature, 1);
    }

    #[test]
    fn the_boiler_heats_one_degree_every_twenty_four_ticks() {
        let mut boiler = lit_boiler();
        for _ in 0..24 {
            boiler.tick();
        }
        assert_eq!(boiler.temperature, 2);
        for _ in 0..72 {
            boiler.tick();
        }
        assert_eq!(boiler.temperature, 5, "96 ticks of burning is 5 degrees");
    }

    #[test]
    fn the_boiler_cools_one_degree_every_forty_five_idle_ticks() {
        let mut boiler = Boiler {
            temperature: 5,
            ..Boiler::new()
        };
        for _ in 0..45 {
            boiler.tick();
        }
        assert_eq!(boiler.temperature, 4);
        for _ in 0..45 {
            boiler.tick();
        }
        assert_eq!(boiler.temperature, 3);
    }

    #[test]
    fn no_steam_below_a_hundred_degrees() {
        let mut boiler = lit_boiler();
        // A working boiler starts at 1 degree (`onWorking`), so 2,370 ticks of
        // burning is 99: no steam step has run at 100 yet.
        for _ in 0..2_370 {
            let step = boiler.tick();
            assert_eq!(step.steam_made, 0);
        }
        assert_eq!(boiler.temperature, 99);
        assert_eq!(boiler.steam_mb, 0);
        assert_eq!(boiler.water_mb, 1_000);
    }

    #[test]
    fn steam_starts_at_a_hundred_degrees_twelve_millibuckets_a_step() {
        let mut boiler = lit_boiler();
        for _ in 0..2_379 {
            boiler.tick();
        }
        assert_eq!(boiler.temperature, 100, "1 + 2379 / 24");
        assert_eq!(boiler.steam_mb, 0);
        let step = boiler.tick(); // tick 2380: 2380 % 10 == 0
        assert_eq!(step.steam_made, 12);
        assert!(step.water_drained);
        assert_eq!(boiler.steam_mb, 12);
        assert_eq!(boiler.water_mb, 999);
    }

    #[test]
    fn a_hot_boiler_makes_six_millibuckets_a_tick() {
        assert_eq!(steam_per_step(500), 60);
        assert_eq!(steam_per_step(100), 12);
        assert_eq!(steam_per_step(250), 30);
        assert_eq!(steam_per_step(0), 0);
    }

    #[test]
    fn the_boiler_drains_one_millibucket_of_water_a_steam_step() {
        let mut boiler = Boiler {
            temperature: 500,
            burn: 5_000,
            burn_total: 5_000,
            water_mb: 1_000,
            ticks: 9,
            ..Boiler::new()
        };
        for _ in 0..100 {
            boiler.tick();
        }
        assert_eq!(boiler.water_mb, 990, "100 ticks is ten steam steps");
        assert_eq!(boiler.steam_mb, 600);
        assert_eq!(boiler.temperature, 500, "burning holds the top temperature");
    }

    #[test]
    fn a_dry_boiler_makes_no_steam_and_says_so() {
        let mut boiler = Boiler {
            temperature: 500,
            ..Boiler::new()
        };
        assert!(boiler.ignite(1_600));
        for _ in 0..20 {
            boiler.tick();
        }
        assert_eq!(boiler.steam_mb, 0);
        assert!(boiler.dry);
    }

    #[test]
    fn water_returning_after_a_dry_spell_explodes_the_boiler() {
        let mut boiler = Boiler {
            temperature: 500,
            ticks: 9,
            ..Boiler::new()
        };
        assert!(boiler.ignite(1_600));
        boiler.tick(); // tick 10: a steam step with no water
        assert!(boiler.dry);
        assert_eq!(boiler.add_water(1_000), 0);
        let mut exploded = false;
        for _ in 0..10 {
            exploded |= boiler.tick().exploded; // tick 20: water is back
        }
        assert!(exploded);
        assert_eq!(boiler.temperature, 0, "the block is gone");
        assert!(!boiler.burning());
        assert_eq!(EXPLOSION_POWER, 2.0);
    }

    #[test]
    fn a_full_steam_tank_vents_four_buckets() {
        let mut boiler = Boiler {
            temperature: 500,
            water_mb: 1_000,
            steam_mb: STEAM_TANK_MB,
            ticks: 9,
            ..Boiler::new()
        };
        let step = boiler.tick();
        assert_eq!(step.steam_made, 0);
        assert_eq!(step.vented_mb, 4_000);
        assert_eq!(boiler.steam_mb, STEAM_TANK_MB);
    }

    #[test]
    fn water_goes_in_only_up_to_the_tank() {
        let mut boiler = Boiler::new();
        assert_eq!(boiler.add_water(20_000), 4_000);
        assert_eq!(boiler.water_mb, WATER_TANK_MB);
        assert_eq!(boiler.steam_room(), STEAM_TANK_MB);
    }

    #[test]
    fn a_turbine_operation_is_ten_ticks_of_thirty_two_eu_from_640_steam() {
        let mut turbine = Turbine {
            steam_mb: TURBINE_STEAM_PER_OPERATION,
            ..Turbine::new()
        };
        let mut money = 0;
        let mut finished = false;
        for _ in 0..10 {
            let step = turbine.tick();
            money += step.energy_made;
            finished |= step.finished;
        }
        assert_eq!(turbine.steam_mb, 0);
        assert_eq!(turbine.energy, 320, "32 EU a tick for ten ticks");
        assert_eq!(money, 320);
        assert_eq!(turbine.water_mb, TURBINE_DISTILLED_WATER_MB);
        assert!(finished);
        assert!(!turbine.running());
        assert_eq!(TURBINE_CAPACITY, 2_048);
        assert_eq!(TURBINE_STEAM_TANK_MB, 16_000);
    }

    #[test]
    fn the_turbine_waits_for_a_whole_640_millibuckets() {
        let mut turbine = Turbine {
            steam_mb: TURBINE_STEAM_PER_OPERATION - 1,
            ..Turbine::new()
        };
        for _ in 0..100 {
            assert_eq!(turbine.tick(), TurbineStep::default());
        }
        assert_eq!(turbine.energy, 0);
        assert_eq!(turbine.steam_mb, 639);
    }

    #[test]
    fn the_turbine_stalls_while_its_buffer_cannot_take_a_tick() {
        let mut turbine = Turbine {
            steam_mb: TURBINE_STEAM_PER_OPERATION,
            energy: TURBINE_CAPACITY - TURBINE_EU_PER_TICK,
            ..Turbine::new()
        };
        let first = turbine.tick();
        assert!(first.started);
        assert_eq!(turbine.progress, 1);
        assert_eq!(turbine.energy, TURBINE_CAPACITY);
        // 32 EU more does not fit: the operation holds where it is.
        let next = turbine.tick();
        assert_eq!(next.energy_made, 0);
        assert_eq!(turbine.progress, 1);
        assert_eq!(turbine.energy, TURBINE_CAPACITY);
        // Room again, and it carries on.
        assert_eq!(
            turbine.take_energy(TURBINE_EU_PER_TICK),
            TURBINE_EU_PER_TICK
        );
        assert_eq!(turbine.tick().energy_made, TURBINE_EU_PER_TICK);
        assert_eq!(turbine.progress, 2);
    }

    #[test]
    fn the_turbine_will_not_start_without_room_for_its_water() {
        let mut turbine = Turbine {
            steam_mb: TURBINE_STEAM_PER_OPERATION,
            water_mb: TURBINE_OUTPUT_TANK_MB,
            ..Turbine::new()
        };
        assert!(!turbine.tick().started);
        assert_eq!(turbine.steam_mb, TURBINE_STEAM_PER_OPERATION);
    }

    #[test]
    fn the_turbine_gives_up_only_what_it_holds() {
        let mut turbine = Turbine {
            energy: 100,
            ..Turbine::new()
        };
        assert_eq!(turbine.take_energy(TURBINE_MAX_TRANSFER), 32);
        assert_eq!(turbine.energy, 68);
        assert_eq!(turbine.take_energy(1_000), 68);
        assert_eq!(turbine.take_energy(1), 0);
    }

    #[test]
    fn an_ore_operation_costs_eight_hundred_eu_over_four_hundred_ticks() {
        let mut macerator = Macerator {
            energy: MACERATOR_CAPACITY,
            ..Macerator::new()
        };
        let mut finished = false;
        for _ in 0..MACERATOR_DURATION {
            finished |= macerator.tick(true) == MaceratorStep::Finished;
        }
        assert!(finished);
        assert_eq!(macerator.progress, 0);
        assert_eq!(
            macerator.energy,
            MACERATOR_CAPACITY - MACERATOR_EUT * MACERATOR_DURATION as i32,
            "2 EU a tick for 400 ticks is 800 EU"
        );
        assert_eq!(macerator.energy, 1_248);
    }

    #[test]
    fn the_ore_recipe_gives_two_crushed_ore_and_no_more() {
        assert_eq!(MACERATOR_CRUSHED, 2);
        assert_eq!(MACERATOR_DURATION, 400);
        assert_eq!(MACERATOR_EUT, 2);
    }

    #[test]
    fn the_macerator_does_not_start_without_energy() {
        let mut macerator = Macerator {
            energy: MACERATOR_EUT - 1,
            ..Macerator::new()
        };
        for _ in 0..100 {
            assert_eq!(macerator.tick(true), MaceratorStep::Idle);
        }
        assert_eq!(macerator.progress, 0);
        assert_eq!(macerator.energy, 1);
    }

    #[test]
    fn the_macerator_does_nothing_without_a_recipe() {
        let mut macerator = Macerator {
            energy: MACERATOR_CAPACITY,
            progress: 7,
        };
        assert_eq!(macerator.tick(false), MaceratorStep::Idle);
        assert_eq!(macerator.progress, 0, "no recipe resets the operation");
        assert_eq!(macerator.energy, MACERATOR_CAPACITY);
    }

    #[test]
    fn the_macerator_holds_its_progress_while_the_power_stops() {
        let mut macerator = Macerator {
            energy: 10,
            progress: 0,
        };
        for _ in 0..5 {
            assert_eq!(macerator.tick(true), MaceratorStep::Working);
        }
        assert_eq!(macerator.energy, 0);
        for _ in 0..50 {
            assert_eq!(macerator.tick(true), MaceratorStep::Idle);
        }
        assert_eq!(
            macerator.progress, 5,
            "the operation waits, it does not regress"
        );
    }

    #[test]
    fn the_recipe_table_holds_the_ore_family_with_its_own_counts() {
        // The default is two crushed ores per ore, `oreMultiplier * 2` with
        // every non-cassiterite material at 1.
        assert_eq!(macerator_output(IRON_ORE), Some((CRUSHED_IRON_ORE, 2)));
        assert_eq!(
            macerator_output(VANILLA_IRON_ORE),
            Some((CRUSHED_IRON_ORE, 2))
        );
        assert_eq!(
            macerator_output("gtceu:deepslate_iron_ore"),
            Some((CRUSHED_IRON_ORE, 2))
        );
        assert_eq!(
            macerator_output("gtceu:deepslate_copper_ore"),
            Some(("gtceu:crushed_copper_ore", 2))
        );
        // The engine's own worldgen raises vanilla copper and iron; both ride.
        assert_eq!(
            macerator_output("minecraft:copper_ore"),
            Some(("gtceu:crushed_copper_ore", 2))
        );
        assert_eq!(
            macerator_output("minecraft:deepslate_copper_ore"),
            Some(("gtceu:crushed_copper_ore", 2))
        );
        assert_eq!(
            macerator_output("gtceu:deepslate_chalcopyrite_ore"),
            Some(("gtceu:crushed_chalcopyrite_ore", 2))
        );
        assert_eq!(
            macerator_output("gtceu:deepslate_pyrite_ore"),
            Some(("gtceu:crushed_pyrite_ore", 2))
        );
        assert_eq!(
            macerator_output("gtceu:tin_ore"),
            Some(("gtceu:crushed_tin_ore", 2))
        );
        // `ore(2, 1)`: cassiterite's ore carries two ingots' worth, four crushed.
        assert_eq!(
            macerator_output("gtceu:cassiterite_ore"),
            Some(("gtceu:crushed_cassiterite_ore", 4))
        );
        // Nothing else crushes: no other metal, no crushed form itself.
        assert_eq!(macerator_output("minecraft:gold_ore"), None);
        assert_eq!(macerator_output("minecraft:diamond_block"), None);
        assert_eq!(macerator_output("gtceu:crushed_iron_ore"), None);
        // The engine registers no tin ore, so none maps.
        assert_eq!(macerator_output("minecraft:tin_ore"), None);
    }

    #[test]
    fn steam_moves_up_to_the_turbines_room() {
        let mut boiler = Boiler {
            steam_mb: 1_000,
            ..Boiler::new()
        };
        let mut turbine = Turbine::new();
        assert_eq!(move_steam(&mut boiler, &mut turbine, 600), 600);
        assert_eq!(boiler.steam_mb, 400);
        assert_eq!(turbine.steam_mb, 600);
        turbine.steam_mb = TURBINE_STEAM_TANK_MB - 5;
        assert_eq!(move_steam(&mut boiler, &mut turbine, 600), 5);
        assert_eq!(boiler.steam_mb, 395);
        assert_eq!(turbine.steam_mb, TURBINE_STEAM_TANK_MB);
        assert_eq!(move_steam(&mut boiler, &mut turbine, 600), 0);
    }

    #[test]
    fn energy_moves_up_to_the_macerators_room() {
        let mut turbine = Turbine {
            energy: 1_000,
            ..Turbine::new()
        };
        let mut macerator = Macerator {
            energy: MACERATOR_CAPACITY - 10,
            ..Macerator::new()
        };
        assert_eq!(
            move_energy(&mut turbine, &mut macerator, TURBINE_MAX_TRANSFER),
            10
        );
        assert_eq!(turbine.energy, 990);
        assert_eq!(macerator.energy, MACERATOR_CAPACITY);
        assert_eq!(
            move_energy(&mut turbine, &mut macerator, TURBINE_MAX_TRANSFER),
            0
        );
    }

    #[test]
    fn one_amp_of_lv_is_the_most_a_transfer_moves() {
        let mut turbine = Turbine {
            energy: 1_000,
            ..Turbine::new()
        };
        let mut macerator = Macerator::new();
        assert_eq!(
            move_energy(&mut turbine, &mut macerator, TURBINE_MAX_TRANSFER),
            32
        );
        assert_eq!(TURBINE_MAX_TRANSFER, 32);
    }

    #[test]
    fn a_saved_machine_comes_back_inside_its_limits() {
        let boiler = Boiler {
            temperature: 9_000,
            water_mb: -50,
            steam_mb: 99_999,
            ..Boiler::new()
        }
        .clamped();
        assert_eq!(boiler.temperature, MAX_TEMPERATURE);
        assert_eq!(boiler.water_mb, 0);
        assert_eq!(boiler.steam_mb, STEAM_TANK_MB);
        let macerator = Macerator {
            energy: -1,
            progress: 9_999,
        }
        .clamped();
        assert_eq!(macerator.energy, 0);
        assert_eq!(macerator.progress, MACERATOR_DURATION);
        let turbine = Turbine {
            steam_mb: -1,
            energy: 99_999,
            progress: 99,
            water_mb: -3,
        }
        .clamped();
        assert_eq!(turbine.steam_mb, 0);
        assert_eq!(turbine.energy, TURBINE_CAPACITY);
        assert_eq!(turbine.water_mb, 0);
        assert_eq!(turbine.progress, TURBINE_DURATION + 1);
    }

    #[test]
    fn the_mixer_spends_seven_eu_a_tick() {
        let mut mixer = Mixer {
            energy: 100,
            ..Mixer::new()
        };
        assert_eq!(mixer.tick(true), MaceratorStep::Working);
        assert_eq!(mixer.energy, 93);
        assert_eq!(mixer.progress, 1);
    }

    #[test]
    fn the_mixer_finishes_a_bronze_operation_when_fed() {
        // 7 EU a tick for 400 ticks is 2,800 EU — more than the buffer holds,
        // so the operation only finishes while the turbine keeps feeding it,
        // as the push queue does in game.
        let mut mixer = Mixer::new();
        let mut finished = false;
        for _ in 0..MIXER_DURATION {
            if mixer.energy < MIXER_EUT {
                mixer.add_energy(TURBINE_MAX_TRANSFER);
            }
            finished |= mixer.tick(true) == MaceratorStep::Finished;
        }
        assert!(finished);
        assert_eq!(mixer.progress, 0);
        assert!(mixer.energy >= 0);
    }

    #[test]
    fn the_mixer_does_not_start_without_energy() {
        let mut mixer = Mixer {
            energy: MIXER_EUT - 1,
            ..Mixer::new()
        };
        for _ in 0..100 {
            assert_eq!(mixer.tick(true), MaceratorStep::Idle);
        }
        assert_eq!(mixer.progress, 0);
        assert_eq!(mixer.energy, MIXER_EUT - 1);
    }

    #[test]
    fn the_mixer_does_nothing_without_a_recipe() {
        let mut mixer = Mixer {
            energy: MIXER_CAPACITY,
            progress: 7,
        };
        assert_eq!(mixer.tick(false), MaceratorStep::Idle);
        assert_eq!(mixer.progress, 0, "no recipe resets the operation");
        assert_eq!(mixer.energy, MIXER_CAPACITY);
    }

    #[test]
    fn the_bronze_recipe_takes_three_copper_and_one_tin() {
        assert_eq!(mixer_output(3, 1), Some(BRONZE_DUST_ITEM));
        // past the recipe's amounts is fine; short of either is not
        assert_eq!(mixer_output(7, 5), Some(BRONZE_DUST_ITEM));
        assert_eq!(mixer_output(2, 1), None);
        assert_eq!(mixer_output(3, 0), None);
        assert_eq!(mixer_output(0, 0), None);
        assert_eq!(MIXER_BRONZE_DUST, 4);
        assert_eq!(MIXER_EUT, 7);
        assert_eq!(MIXER_DURATION, 400);
    }

    #[test]
    fn the_steam_macerator_burns_two_mb_a_tick() {
        let mut steam_macerator = SteamMacerator {
            steam_mb: 100,
            ..SteamMacerator::new()
        };
        assert_eq!(steam_macerator.tick(true), MaceratorStep::Working);
        assert_eq!(steam_macerator.steam_mb, 98);
        assert_eq!(steam_macerator.progress, 1);
    }

    #[test]
    fn the_steam_macerator_finishes_an_operation_on_one_tank_full() {
        // 2 mB a tick for 800 ticks is 1,600 mB: one operation out of the
        // sixteen-bucket tank, with the rest left for the next.
        let mut steam_macerator = SteamMacerator {
            steam_mb: STEAM_MACERATOR_TANK_MB,
            ..SteamMacerator::new()
        };
        let mut finished = false;
        for _ in 0..STEAM_MACERATOR_DURATION {
            finished |= steam_macerator.tick(true) == MaceratorStep::Finished;
        }
        assert!(finished);
        assert_eq!(
            steam_macerator.steam_mb,
            STEAM_MACERATOR_TANK_MB - STEAM_MACERATOR_STEAM_PER_OPERATION
        );
        assert_eq!(steam_macerator.progress, 0);
    }

    #[test]
    fn the_steam_macerator_idles_without_a_recipe_or_steam() {
        let mut steam_macerator = SteamMacerator {
            steam_mb: 1,
            ..SteamMacerator::new()
        };
        assert_eq!(steam_macerator.tick(false), MaceratorStep::Idle);
        assert_eq!(steam_macerator.tick(true), MaceratorStep::Idle);
        assert_eq!(steam_macerator.progress, 0);
        assert_eq!(steam_macerator.steam_mb, 1);
    }

    #[test]
    fn the_steam_macerator_tank_holds_sixteen_buckets() {
        let mut steam_macerator = SteamMacerator::new();
        assert_eq!(steam_macerator.add_steam(20_000), 4_000);
        assert_eq!(steam_macerator.steam_mb, STEAM_MACERATOR_TANK_MB);
    }

    #[test]
    fn the_lp_steam_macerator_is_twice_as_slow_as_the_eu_one() {
        assert_eq!(STEAM_MACERATOR_DURATION, MACERATOR_DURATION * 2);
        assert_eq!(STEAM_MACERATOR_STEAM_PER_OPERATION, 1_600);
    }

    #[test]
    fn the_steam_alloy_smelter_burns_sixteen_mb_a_tick() {
        let mut smelter = SteamAlloySmelter {
            steam_mb: 100,
            ..SteamAlloySmelter::new()
        };
        assert_eq!(smelter.tick(true), MaceratorStep::Working);
        assert_eq!(smelter.steam_mb, 84);
        assert_eq!(smelter.progress, 1);
    }

    #[test]
    fn the_steam_alloy_smelter_finishes_an_operation_on_two_and_a_half_buckets() {
        // 16 mB a tick for 400 ticks is 6,400 mB: GTM's 16 EU/t bronze recipe
        // at the low-pressure conversion rate, out of the sixteen-bucket tank.
        let mut smelter = SteamAlloySmelter {
            steam_mb: STEAM_ALLOY_SMELTER_TANK_MB,
            ..SteamAlloySmelter::new()
        };
        let mut finished = false;
        for _ in 0..STEAM_ALLOY_SMELTER_DURATION {
            finished |= smelter.tick(true) == MaceratorStep::Finished;
        }
        assert!(finished);
        assert_eq!(
            smelter.steam_mb,
            STEAM_ALLOY_SMELTER_TANK_MB - STEAM_ALLOY_SMELTER_STEAM_PER_OPERATION
        );
        assert_eq!(smelter.progress, 0);
    }

    #[test]
    fn the_steam_alloy_smelter_idles_without_a_recipe_or_steam() {
        let mut smelter = SteamAlloySmelter {
            steam_mb: 15,
            ..SteamAlloySmelter::new()
        };
        assert_eq!(smelter.tick(false), MaceratorStep::Idle);
        // Fifteen mB is one short of the sixteen a tick pays.
        assert_eq!(smelter.tick(true), MaceratorStep::Idle);
        assert_eq!(smelter.progress, 0);
        assert_eq!(smelter.steam_mb, 15);
    }

    #[test]
    fn the_steam_alloy_smelter_tank_holds_sixteen_buckets() {
        let mut smelter = SteamAlloySmelter::new();
        assert_eq!(smelter.add_steam(20_000), 4_000);
        assert_eq!(smelter.steam_mb, STEAM_ALLOY_SMELTER_TANK_MB);
    }

    #[test]
    fn the_lp_steam_alloy_smelter_is_twice_as_slow_as_the_eu_one() {
        assert_eq!(STEAM_ALLOY_SMELTER_DURATION, ALLOY_SMELTER_DURATION * 2);
        assert_eq!(STEAM_ALLOY_SMELTER_STEAM_PER_OPERATION, 6_400);
    }

    #[test]
    fn the_alloy_smelter_output_needs_three_copper_and_one_tin() {
        assert_eq!(
            alloy_smelter_output(3, 1),
            Some(BRONZE_INGOT_ITEM),
            "GTM's bronze recipe, in any input-form variant"
        );
        assert_eq!(alloy_smelter_output(4, 2), Some(BRONZE_INGOT_ITEM));
        assert_eq!(alloy_smelter_output(2, 1), None);
        assert_eq!(alloy_smelter_output(3, 0), None);
    }

    #[test]
    fn the_simple_steam_tables_carry_gtm_s_own_entries() {
        let poppy = simple_steam_recipe(SIMPLE_STEAM_EXTRACTOR, "minecraft:poppy")
            .expect("GTM's extractor dye recipe");
        assert_eq!(poppy.output, "minecraft:red_dye");
        assert_eq!((poppy.input_count, poppy.output_count), (1, 2));
        assert_eq!(
            (poppy.duration, poppy.mb_per_tick),
            (800, 2),
            "the type's 400-tick, 2-EU default, doubled"
        );
        let sand = simple_steam_recipe(SIMPLE_STEAM_COMPRESSOR, "minecraft:sand")
            .expect("GTM's compressor recipe");
        assert_eq!(
            (sand.input_count, sand.output_count, sand.duration),
            (4, 1, 600),
            "4 sand into sandstone at the doubled 300 ticks"
        );
        let hay = simple_steam_recipe(SIMPLE_STEAM_FORGE_HAMMER, "minecraft:hay_block")
            .expect("GTM's forge hammer recipe");
        assert_eq!(
            (hay.output, hay.output_count, hay.duration),
            ("minecraft:wheat", 9, 400),
            "the hay block's doubled 200 ticks"
        );
        assert_eq!(
            simple_steam_recipe(SIMPLE_STEAM_EXTRACTOR, "minecraft:iron_ore"),
            None
        );
        // The machine keys the table, as GTM's machines each run their own
        // recipe type: the furnace's and the rock crusher's are empty, so
        // they match nothing an input of another machine's table would.
        assert_eq!(
            simple_steam_recipe(SIMPLE_STEAM_FURNACE, "minecraft:sand"),
            None,
            "the furnace's table is empty"
        );
        assert_eq!(
            simple_steam_recipe(SIMPLE_STEAM_ROCK_CRUSHER, "minecraft:sand"),
            None,
            "the rock crusher's table is empty"
        );
    }

    #[test]
    fn the_forge_hammer_hammers_the_two_metals_into_plates() {
        let iron = simple_steam_recipe(SIMPLE_STEAM_FORGE_HAMMER, "gtceu:iron_ingot")
            .expect("GTM's hammer_iron_to_plate");
        assert_eq!(iron.output, "gtceu:iron_plate");
        assert_eq!(
            (iron.input_count, iron.output_count),
            (3, 2),
            "three ingots into two plates, as the recipe builder carries"
        );
        assert_eq!(
            (iron.duration, iron.mb_per_tick),
            (112, 16),
            "iron's mass (26 + 30 = 56 ticks) at EUt 16, doubled for low pressure"
        );
        let bronze = simple_steam_recipe(SIMPLE_STEAM_FORGE_HAMMER, "gtceu:bronze_ingot")
            .expect("GTM's hammer_bronze_to_plate");
        assert_eq!(bronze.output, "gtceu:bronze_plate");
        assert_eq!((bronze.input_count, bronze.output_count), (3, 2));
        assert_eq!(
            (bronze.duration, bronze.mb_per_tick),
            (152, 16),
            "bronze's component average ((118 + 3×63)/4 = 76 ticks), doubled"
        );
        // The plates answer to no other machine's table, and the ingots mean
        // nothing to the machines that are not the hammer:
        assert_eq!(
            simple_steam_recipe(SIMPLE_STEAM_COMPRESSOR, "gtceu:iron_ingot"),
            None
        );
        assert_eq!(
            simple_steam_recipe(SIMPLE_STEAM_FURNACE, "gtceu:bronze_ingot"),
            None,
            "the furnace's table is empty"
        );
        // And the hammering leaves the vanilla entries untouched:
        let dripstone = simple_steam_recipe(SIMPLE_STEAM_FORGE_HAMMER, "minecraft:dripstone_block")
            .expect("GTM's dripstone entry");
        assert_eq!(
            (dripstone.output, dripstone.duration),
            ("minecraft:pointed_dripstone", 600)
        );
    }

    #[test]
    fn the_forge_hammer_crushes_the_ore_family() {
        // `hammer_<mat>_ore_to_crushed_ore`: 10 ticks at EUt 16, doubled to
        // 20, one ore in, `oreMultiplier` crushed ores out.
        for (input, output) in [
            ("gtceu:iron_ore", "gtceu:crushed_iron_ore"),
            ("gtceu:deepslate_iron_ore", "gtceu:crushed_iron_ore"),
            ("minecraft:iron_ore", "gtceu:crushed_iron_ore"),
            ("gtceu:deepslate_copper_ore", "gtceu:crushed_copper_ore"),
            ("minecraft:copper_ore", "gtceu:crushed_copper_ore"),
            ("minecraft:deepslate_copper_ore", "gtceu:crushed_copper_ore"),
            (
                "gtceu:deepslate_chalcopyrite_ore",
                "gtceu:crushed_chalcopyrite_ore",
            ),
            ("gtceu:deepslate_pyrite_ore", "gtceu:crushed_pyrite_ore"),
            ("gtceu:tin_ore", "gtceu:crushed_tin_ore"),
        ] {
            let recipe = simple_steam_recipe(SIMPLE_STEAM_FORGE_HAMMER, input)
                .unwrap_or_else(|| panic!("GTM's {input} hammer entry"));
            assert_eq!(recipe.output, output);
            assert_eq!(
                (recipe.input_count, recipe.output_count),
                (1, 1),
                "{input}: one ore, one crushed ore"
            );
            assert_eq!(
                (recipe.duration, recipe.mb_per_tick),
                (20, 16),
                "{input}: 10 ticks at EUt 16, doubled"
            );
        }
        // `ore(2, 1)`: cassiterite's hammer output is two crushed ores.
        let cass = simple_steam_recipe(SIMPLE_STEAM_FORGE_HAMMER, "gtceu:cassiterite_ore")
            .expect("GTM's cassiterite hammer entry");
        assert_eq!(cass.output, "gtceu:crushed_cassiterite_ore");
        assert_eq!((cass.input_count, cass.output_count), (1, 2));
        // The ores answer to no other machine's table.
        assert_eq!(
            simple_steam_recipe(SIMPLE_STEAM_COMPRESSOR, "gtceu:tin_ore"),
            None
        );
    }

    #[test]
    fn the_simple_steam_machine_burns_the_recipe_rate() {
        let recipe =
            simple_steam_recipe(SIMPLE_STEAM_COMPRESSOR, "minecraft:sand").expect("a recipe");
        let mut machine = SimpleSteamMachine::new();
        machine.add_steam(1_200);
        for tick in 1..600 {
            assert_eq!(machine.tick(Some(&recipe)), MaceratorStep::Working);
            assert_eq!(machine.steam_mb, 1_200 - 2 * tick);
        }
        assert_eq!(machine.tick(Some(&recipe)), MaceratorStep::Finished);
        assert_eq!(machine.progress, 0);
        assert_eq!(machine.steam_mb, 0);
    }

    #[test]
    fn the_simple_steam_machine_idles_without_a_recipe_or_steam() {
        let recipe = simple_steam_recipe(SIMPLE_STEAM_FORGE_HAMMER, "minecraft:hay_block")
            .expect("a recipe");
        let mut machine = SimpleSteamMachine::new();
        machine.add_steam(800);
        machine.progress = 5;
        assert_eq!(machine.tick(None), MaceratorStep::Idle);
        assert_eq!(machine.progress, 0, "a missing input ends the operation");
        assert_eq!(machine.tick(Some(&recipe)), MaceratorStep::Working);
        let mut dry = SimpleSteamMachine::new();
        assert_eq!(dry.tick(Some(&recipe)), MaceratorStep::Idle);
        assert_eq!(dry.progress, 0);
    }

    #[test]
    fn the_simple_steam_machine_tank_holds_sixteen_buckets() {
        let mut machine = SimpleSteamMachine::new();
        assert_eq!(machine.add_steam(20_000), 4_000);
        assert_eq!(machine.steam_mb, SIMPLE_STEAM_TANK_MB);
    }

    #[test]
    fn the_simple_steam_machine_clamps_like_the_others() {
        let machine = SimpleSteamMachine {
            steam_mb: -5,
            progress: 9_999,
        }
        .clamped();
        assert_eq!(machine.steam_mb, 0);
        assert_eq!(machine.progress, SIMPLE_STEAM_MAX_DURATION);
    }

    #[test]
    fn the_mixer_clamps_like_the_macerator() {
        let mixer = Mixer {
            energy: -5,
            progress: 9_999,
        }
        .clamped();
        assert_eq!(mixer.energy, 0);
        assert_eq!(mixer.progress, MIXER_DURATION);
    }

    #[test]
    fn the_bronze_pipe_numbers() {
        // Bronze's base 20 mB/t times the size multiplier, tank = ×20.
        assert_eq!(PIPE_SMALL_THROUGHPUT, 40);
        assert_eq!(PIPE_NORMAL_THROUGHPUT, 120);
        assert_eq!(PIPE_SMALL_CAPACITY, 800);
        assert_eq!(PIPE_NORMAL_CAPACITY, 2_400);
        assert_eq!(PIPE_FREQUENCY, 5);
    }

    #[test]
    fn a_full_small_pipe_gives_out_half_its_capacity() {
        // 800 mB in an 800-mB pipe: one pass exports the 400-mB half.
        assert_eq!(
            pipe_distribution(800, PIPE_SMALL_CAPACITY, None, &[(0, 800)]),
            vec![(0, 400)]
        );
        // The normal pipe's half is 1,200.
        assert_eq!(
            pipe_distribution(2_400, PIPE_NORMAL_CAPACITY, None, &[(0, 2_400)]),
            vec![(0, 1_200)]
        );
    }

    #[test]
    fn a_small_fill_goes_whole() {
        // Below the half-capacity ceiling, the candidate takes all it has room
        // for: no scaling.
        assert_eq!(
            pipe_distribution(100, PIPE_SMALL_CAPACITY, None, &[(0, 800)]),
            vec![(0, 100)]
        );
    }

    #[test]
    fn the_pass_splits_by_room_share() {
        // Equal rooms split the half-capacity evenly…
        assert_eq!(
            pipe_distribution(800, PIPE_SMALL_CAPACITY, None, &[(0, 400), (1, 400)]),
            vec![(0, 200), (1, 200)]
        );
        // …unequal rooms split it in proportion: 600:200 of 800 available
        // gives 300:100 of the 400-mB ceiling.
        assert_eq!(
            pipe_distribution(800, PIPE_SMALL_CAPACITY, None, &[(0, 600), (1, 200)]),
            vec![(0, 300), (1, 100)]
        );
    }

    #[test]
    fn the_received_face_is_skipped() {
        // The face the pipe last received from is left out of the pass.
        assert_eq!(
            pipe_distribution(800, PIPE_SMALL_CAPACITY, Some(0), &[(0, 400), (1, 400)]),
            vec![(1, 400)]
        );
    }

    #[test]
    fn a_zero_share_still_tries_one_millibucket() {
        // Two candidates each scale to 0 of the 1-mB fill; GTM tries 1 mB on
        // the first and the emptied pipe ends the pass.
        assert_eq!(
            pipe_distribution(1, PIPE_SMALL_CAPACITY, None, &[(0, 10), (1, 10)]),
            vec![(0, 1)]
        );
    }

    #[test]
    fn an_empty_or_candidateless_pipe_exports_nothing() {
        assert_eq!(
            pipe_distribution(0, PIPE_SMALL_CAPACITY, None, &[(0, 800)]),
            Vec::<(usize, i32)>::new()
        );
        assert_eq!(
            pipe_distribution(800, PIPE_SMALL_CAPACITY, None, &[]),
            Vec::<(usize, i32)>::new()
        );
    }
}
