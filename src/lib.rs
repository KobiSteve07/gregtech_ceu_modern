//! GregTech CEu Modern for Horizon: the opening steam chain.
//!
//! The hand tools' per-material tints are baked into their layer textures at
//! content-write time (`tools/assemble_tools.py`, `tint_png`) — a 26.3 item
//! model cannot name a runtime tint source, so each material's model names its
//! own baked copies of GT's grayscale head/overlay masks.
//!
//! The behaviour and every number live in [`runtime`], a plain module with no
//! `mod_api` types. This file is the glue written for the flat SDK package:
//!
//! - **`register`** declares one block entity type per machine, the boiler's
//!   fuel slot and the macerator's two, the boiler's and turbine's tanks, and
//!   the turbine's emitter and the macerator's receiver buffers (the mod API's
//!   default `block_container` / `block_fluids` / `block_energy` declarations).
//! - **[`MachinePart`]** answers the moments that belong to those blocks: the
//!   facing a placed machine takes (`state_for_placement`), that its block
//!   entity ticks, and one server tick of it.
//! - **`right_click_block`** inserts fuel or ore, or reads the machine.
//! - **`level_tick_post`** moves the boiler's steam into the turbine and the
//!   turbine's EU into the macerator, after every block entity is back in the
//!   world (a block entity is out of the world during its own tick).
//! - **`register_commands`** / **`run_mod_command`** carry `/gtceu status`,
//!   `/gtceu take` and `/gtceu fill`.
//!
//! The saved compound keeps exactly the keys the retired bundle used — the
//! machine state, the engine's `fluids` list and `energy` — so a save taken by
//! the old package reads back here and the pin's default capability providers
//! find the tanks and the buffer where they expect them.
pub mod runtime;

#[cfg(feature = "jei")]
mod machine_jei;
mod machine_ui;
mod worldgen;

use std::sync::Mutex;

use mod_api::{
    self, BlockEntityPart, BlockEntityTickEvent, BlockPart, BlockState, BlockUpdateFlags, Command,
    CommandArgumentValue, Compound, Direction, ExplosionInteraction, ExplosionSettings, Flow, Hand,
    Hooks, HostSide, HostTransaction, Identifier, InteractionResult, ItemKey, ItemPlace,
    ItemResource, ItemStack, LevelRef, ModContainer, ModEnergyBuffer, ModFluidTanks, PlayerRef,
    Registrar, RegistrationContext, RightClickBlockEvent, ServerHost, StateForPlacementEvent, Tag,
    Text,
};

use crate::runtime::{
    ALLOY_SMELTER_BRONZE_INGOTS, ALLOY_SMELTER_COPPER, ALLOY_SMELTER_EUT, ALLOY_SMELTER_TIN,
    BRONZE_DUST_ITEM, BRONZE_INGOT_ITEM, Boiler, COPPER_DUST_ITEM, COPPER_INGOT_ITEM,
    MACERATOR_CAPACITY, MACERATOR_DURATION, MACERATOR_EUT, MAX_TEMPERATURE, MIXER_BRONZE_DUST,
    MIXER_CAPACITY, MIXER_COPPER_DUST, MIXER_DURATION, MIXER_EUT, MIXER_TIN_DUST, Macerator,
    MaceratorStep, Mixer, PIPE_FREQUENCY, PIPE_NORMAL_CAPACITY, PIPE_SMALL_CAPACITY,
    PUMP_CYCLE_TICKS, PUMP_STEAM_PER_OPERATION, PUMP_TANK_MB, PUMP_WATER_PER_OPERATION,
    SIMPLE_STEAM_COMPRESSOR as STEAM_COMPRESSOR, SIMPLE_STEAM_EXTRACTOR as STEAM_EXTRACTOR,
    SIMPLE_STEAM_FORGE_HAMMER as STEAM_FORGE_HAMMER, SIMPLE_STEAM_FURNACE as STEAM_FURNACE,
    SIMPLE_STEAM_MAX_DURATION, SIMPLE_STEAM_ROCK_CRUSHER as STEAM_ROCK_CRUSHER,
    SIMPLE_STEAM_TANK_MB, STEAM_ALLOY_SMELTER_DURATION, STEAM_ALLOY_SMELTER_TANK_MB,
    STEAM_MACERATOR_CONVERSION, STEAM_MACERATOR_DURATION, STEAM_MACERATOR_TANK_MB, STEAM_TANK_MB,
    SimpleSteamMachine, SimpleSteamRecipe, SteamAlloySmelter, SteamMacerator, TIN_DUST_ITEM,
    TIN_INGOT_ITEM, TURBINE_CAPACITY, TURBINE_DURATION, TURBINE_MAX_TRANSFER,
    TURBINE_OUTPUT_TANK_MB, TURBINE_STEAM_TANK_MB, Turbine, WATER_TANK_MB, alloy_smelter_output,
    burn_ticks_for, macerator_output, mixer_output, pipe_distribution, simple_steam_recipe,
};

const BOILER: &str = "gtceu:lp_steam_solid_boiler";
const TURBINE: &str = "gtceu:lv_steam_turbine";
const MACERATOR: &str = "gtceu:lv_macerator";
const MIXER: &str = "gtceu:lv_mixer";
const STEAM_MACERATOR: &str = "gtceu:lp_steam_macerator";
const STEAM_ALLOY_SMELTER: &str = "gtceu:lp_steam_alloy_smelter";
// The LP steam pump — GTM carries no steam pump; the port grounds one in
// GTM's electric `PumpMachine` (a world-water source, a buffered tank, an
// auto-output face), in the `lp_steam` family. See `tools/assemble_pump.py`.
const PUMP: &str = "gtceu:lp_steam_pump";
// The two bronze fluid pipes. GTM registers a pipe block per material and
// size (`bronze_small_fluid_pipe`); the port does not carry the material
// system, and its machine recipes already consume the tag-prefix item ids,
// so those ids are the pipe blocks themselves — one id per pipe.
const PIPE_SMALL: &str = "gtceu:bronze_pipe_small_fluid";
const PIPE_NORMAL: &str = "gtceu:bronze_pipe_normal_fluid";
const STEAM: &str = "gtceu:steam";
const DISTILLED_WATER: &str = "gtceu:distilled_water";
const WATER: &str = "minecraft:water";
/// The only bucket the boiler takes: a right click with it fills the water
/// tank and leaves an empty bucket behind, as GT's solid boiler does.
const WATER_BUCKET_ITEM: &str = "minecraft:water_bucket";
const BUCKET_ITEM: &str = "minecraft:bucket";
/// The blockstate property GT switches on its machines while they work.
const STATUS: &str = "recipe_logic_status";
const FACING: &str = "facing";
// The saved keys: everything but the item slots (the engine saves those) and
// the tank amounts (the engine's `fluids` list).
const KEY_TEMPERATURE: &str = "temperature";
const KEY_BURN: &str = "burn";
const KEY_BURN_TOTAL: &str = "burn_total";
const KEY_TICKS: &str = "ticks";
const KEY_COOLDOWN: &str = "cooldown";
const KEY_DRY: &str = "dry";
const KEY_PROGRESS: &str = "progress";
const KEY_ENERGY: &str = "energy";
const KEY_FLUIDS: &str = "fluids";
/// GT's `setActive` flag: a hand-tool hammer's halt, kept in the saved data so
/// the ticks' status writes cannot undo it. A missing key means active.
const KEY_ACTIVE: &str = "active";
// The pipe's saved keys: its tick counter, on GT's five-tick export cycle,
// and the face index it last received fluid from — the face its next export
// pass skips, as GTM's `lastReceivedFrom` does. `-1` is "no face".
const KEY_PIPE_TICKS: &str = "pipe_ticks";
const KEY_PIPE_RECEIVED: &str = "pipe_received";
// The pump's saved key: its tick counter, on GTM's eighty-tick pump cycle.
const KEY_PUMP_TICKS: &str = "pump_ticks";

// Tank indices, in the order the `fluids` list holds them.
const BOILER_WATER: usize = 0;
const BOILER_STEAM: usize = 1;
const TURBINE_STEAM: usize = 0;
const TURBINE_WATER: usize = 1;
// The pump's two tanks: the family's steam input and GTM's pump-cache water.
const PUMP_STEAM: usize = 0;
const PUMP_WATER: usize = 1;

// Slot indices.
const BOILER_FUEL: usize = 0;
const MACERATOR_INPUT: usize = 0;
const MACERATOR_OUTPUT: usize = 1;
// The mixer's two input slots and its output: GT's mixer reads its recipe's
// inputs from any of its item slots, so the pair is matched across both.
const MIXER_INPUT_A: usize = 0;
const MIXER_INPUT_B: usize = 1;
const MIXER_OUTPUT: usize = 2;
// The LP steam macerator's input and output, and its single steam tank.
const STEAM_MACERATOR_INPUT: usize = 0;
const STEAM_MACERATOR_OUTPUT: usize = 1;
const STEAM_MACERATOR_STEAM: usize = 0;
// The LP steam alloy smelter's two inputs and output, as the mixer's, and its
// single steam tank.
const STEAM_ALLOY_SMELTER_INPUT_A: usize = 0;
const STEAM_ALLOY_SMELTER_INPUT_B: usize = 1;
const STEAM_ALLOY_SMELTER_OUTPUT: usize = 2;
const STEAM_ALLOY_SMELTER_STEAM: usize = 0;
// The five simple steam machines' input and output — one of each, as the
// steam macerator's, since `registerSimpleSteamMachines` builds them all from
// `SimpleSteamMachine` and every recipe type they carry is `(1, 1)` — and
// their single steam tank.
const SIMPLE_STEAM_INPUT: usize = 0;
const SIMPLE_STEAM_OUTPUT: usize = 1;
const SIMPLE_STEAM_TANK: usize = 0;

fn read_int(nbt: &Compound, key: &str) -> i32 {
    match nbt.get(&key.into()) {
        Some(Tag::Int(value)) => *value,
        _ => 0,
    }
}

fn write_int(nbt: &mut Compound, key: &str, value: i32) {
    nbt.insert(key.into(), Tag::Int(value));
}

fn read_bool(nbt: &Compound, key: &str) -> bool {
    read_int(nbt, key) != 0
}

/// Whether the machine at the saved data is switched on, as GT's `isActive`:
/// every machine starts active, and only a hand-tool hammer halts it — the
/// forge hammer machine's own block item ends in `_hammer` but is no tool.
fn read_active(nbt: &Compound) -> bool {
    match nbt.get(&KEY_ACTIVE.into()) {
        Some(Tag::Int(value)) => *value != 0,
        _ => true,
    }
}

/// The face index a pipe last received fluid from, as GTM's `lastReceivedFrom`:
/// `-1` is "no face", the default a fresh pipe carries. `read_int`'s `0` would
/// be the Down face, and a pipe whose only candidate is Down would skip it
/// forever — so the missing key reads as `-1`, not `0`.
fn read_pipe_received(nbt: &Compound) -> i32 {
    match nbt.get(&KEY_PIPE_RECEIVED.into()) {
        Some(Tag::Int(value)) => *value,
        _ => -1,
    }
}

/// One tank of the engine's `fluids` list: its fluid and its amount.
type Tank = (Option<String>, i32);

fn read_tanks(nbt: &Compound, count: usize) -> Vec<Tank> {
    let list = match nbt.get(&KEY_FLUIDS.into()) {
        Some(Tag::List(list)) => list,
        _ => return vec![(None, 0); count],
    };
    let mut tanks: Vec<Tank> = list
        .iter()
        .take(count)
        .map(|tag| match tag {
            Tag::Compound(map) => (
                match map.get(&"Fluid".into()) {
                    Some(Tag::String(fluid)) if fluid.to_string_lossy() != "minecraft:empty" => {
                        Some(fluid.to_string_lossy())
                    }
                    _ => None,
                },
                match map.get(&"Amount".into()) {
                    Some(Tag::Int(amount)) => *amount,
                    _ => 0,
                },
            ),
            _ => (None, 0),
        })
        .collect();
    tanks.resize(count, (None, 0));
    tanks
}

/// The `fluids` list tag for `tanks`, in the shape the engine saves them.
fn tanks_tag(tanks: &[Tank]) -> Tag {
    let list = tanks
        .iter()
        .map(|(fluid, amount)| {
            let mut map = Compound::new();
            map.insert(
                "Fluid".into(),
                Tag::String(fluid.as_deref().unwrap_or("minecraft:empty").into()),
            );
            map.insert("Amount".into(), Tag::Int(*amount));
            Tag::Compound(map)
        })
        .collect();
    Tag::List(list)
}

fn write_tanks(nbt: &mut Compound, tanks: &[Tank]) {
    nbt.insert(KEY_FLUIDS.into(), tanks_tag(tanks));
}

/// One saved integer key on a live block entity view.
fn set_int(view: &mut mod_api::BlockEntityView<'_>, key: &str, value: i32) {
    let _ = view.set_nbt(key.into(), Some(Tag::Int(value)));
}

/// The amount in one tank, and nothing where it holds another fluid.
fn tank_amount(tanks: &[Tank], index: usize, fluid: &str) -> i32 {
    match tanks.get(index) {
        Some((Some(name), amount)) if name == fluid => *amount,
        _ => 0,
    }
}

/// Put `amount` of `fluid` in tank `index`, keeping the fluid it already holds.
fn set_tank(tanks: &mut [Tank], index: usize, fluid: &str, amount: i32) {
    if let Some(tank) = tanks.get_mut(index) {
        if amount <= 0 {
            // An emptied tank holds nothing, as `store_boiler` writes it.
            *tank = (None, 0);
            return;
        }
        let holds = tank.0.as_deref() == Some(fluid) || tank.0.is_none();
        if holds {
            *tank = (Some(fluid.to_owned()), amount);
        }
    }
}

/// The block id at `pos`, if the position is loaded.
fn block_at(host: &dyn mod_api::Host, level: LevelRef, pos: [i32; 3]) -> Option<String> {
    level
        .block(host, pos)
        .and_then(|block| block.id(host).map(str::to_owned))
}

/// The saved compound of the block entity at `pos`.
fn entity_data(host: &dyn mod_api::Host, level: LevelRef, pos: [i32; 3]) -> Option<Compound> {
    host.block_entity(level, pos)?.data(host)
}

/// Merge `data` into the block entity at `pos`, as `/data merge block` does.
fn merge_data(host: &mut dyn ServerHost, level: LevelRef, pos: [i32; 3], data: Compound) {
    if let Some(entity) = host.block_entity(level, pos) {
        let _ = entity.merge_data(host, data);
    }
}

fn is_machine(block: &str) -> bool {
    matches!(
        block,
        BOILER
            | TURBINE
            | MACERATOR
            | MIXER
            | STEAM_MACERATOR
            | STEAM_ALLOY_SMELTER
            | STEAM_EXTRACTOR
            | STEAM_COMPRESSOR
            | STEAM_FORGE_HAMMER
            | STEAM_FURNACE
            | STEAM_ROCK_CRUSHER
            | PUMP
    )
}

// ---------------------------------------------------------------------------
// Registration: the block entity types and the default capabilities
// ---------------------------------------------------------------------------

#[derive(Default)]
struct Mod;

#[mod_api::sunrise_mod]
impl Hooks for Mod {
    /// Hand JEI the machine-category plugin when it posts its discovery event:
    /// with the built-in extra disabled the event never posts, and the port's
    /// recipes simply do not appear beside the screens. Gated with the module
    /// behind the `jei` cargo feature, so a default build neither compiles nor
    /// links the plugin (see Cargo.toml).
    #[cfg(feature = "jei")]
    #[subscribe]
    fn on_jei_plugins(
        &self,
        _: &mut dyn mod_api::ClientHost,
        event: &mut jei::RegisterJeiPluginsEvent,
    ) {
        event.register(std::sync::Arc::new(machine_jei::GtceuJeiPlugin::default()));
    }

    /// Declare the three machines' block entities, slots, tanks and buffers.
    /// The blocks themselves come from `data/gtceu/horizon/block/`; a type may
    /// name a block declared later, and the game creates the entity for it.
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let boiler = r
            .block_entity_type("lp_steam_solid_boiler")
            .blocks(&[BOILER])
            .build();
        let turbine = r
            .block_entity_type("lv_steam_turbine")
            .blocks(&[TURBINE])
            .build();
        let macerator = r
            .block_entity_type("lv_macerator")
            .blocks(&[MACERATOR])
            .build();
        let mixer = r.block_entity_type("lv_mixer").blocks(&[MIXER]).build();
        let steam_macerator = r
            .block_entity_type("lp_steam_macerator")
            .blocks(&[STEAM_MACERATOR])
            .build();
        let steam_alloy_smelter = r
            .block_entity_type("lp_steam_alloy_smelter")
            .blocks(&[STEAM_ALLOY_SMELTER])
            .build();
        let pump = r.block_entity_type("lp_steam_pump").blocks(&[PUMP]).build();
        // One pipe type for both bronze pipes: the tick reads the block id to
        // find the pipe's capacity, as the machines' tick reads it to find
        // their machine.
        let pipe = r
            .block_entity_type("bronze_pipe")
            .blocks(&[PIPE_SMALL, PIPE_NORMAL])
            .build();

        let _ = r.block_entity_part(&boiler, MachinePart);
        let _ = r.block_entity_part(&turbine, MachinePart);
        let _ = r.block_entity_part(&macerator, MachinePart);
        let _ = r.block_entity_part(&mixer, MachinePart);
        let _ = r.block_entity_part(&steam_macerator, MachinePart);
        let _ = r.block_entity_part(&steam_alloy_smelter, MachinePart);
        let _ = r.block_entity_part(&pump, MachinePart);
        let _ = r.block_entity_part(&pipe, PipePart);

        let boiler_block = r.block_key(BOILER);
        let turbine_block = r.block_key(TURBINE);
        let macerator_block = r.block_key(MACERATOR);
        let mixer_block = r.block_key(MIXER);
        let steam_macerator_block = r.block_key(STEAM_MACERATOR);
        let steam_alloy_smelter_block = r.block_key(STEAM_ALLOY_SMELTER);
        let pump_block = r.block_key(PUMP);
        let all = |count: usize| -> Vec<usize> { (0..count).collect() };

        // `native_block_entity_container`: the boiler's fuel slot, the
        // macerator's input and output, the mixer's and the steam alloy
        // smelter's two inputs and output. The turbine holds no items.
        r.block_container(
            &boiler_block,
            ModContainer {
                slots: 1,
                faces: std::array::from_fn(|_| vec![BOILER_FUEL]),
                inputs: vec![BOILER_FUEL],
                outputs: vec![],
                insert_rules: vec![],
                menu: Some("gtceu:machine_1".to_owned()),
            },
        );
        r.block_container(
            &macerator_block,
            ModContainer {
                slots: 2,
                faces: std::array::from_fn(|_| all(2)),
                inputs: vec![MACERATOR_INPUT],
                outputs: vec![MACERATOR_OUTPUT],
                insert_rules: vec![],
                menu: Some("gtceu:machine_2".to_owned()),
            },
        );
        r.block_container(
            &mixer_block,
            ModContainer {
                slots: 3,
                faces: std::array::from_fn(|_| all(3)),
                inputs: vec![MIXER_INPUT_A, MIXER_INPUT_B],
                outputs: vec![MIXER_OUTPUT],
                insert_rules: vec![],
                menu: Some("gtceu:machine_3".to_owned()),
            },
        );
        r.block_container(
            &steam_macerator_block,
            ModContainer {
                slots: 2,
                faces: std::array::from_fn(|_| all(2)),
                inputs: vec![STEAM_MACERATOR_INPUT],
                outputs: vec![STEAM_MACERATOR_OUTPUT],
                insert_rules: vec![],
                menu: Some("gtceu:machine_2".to_owned()),
            },
        );
        r.block_container(
            &steam_alloy_smelter_block,
            ModContainer {
                slots: 3,
                faces: std::array::from_fn(|_| all(3)),
                inputs: vec![STEAM_ALLOY_SMELTER_INPUT_A, STEAM_ALLOY_SMELTER_INPUT_B],
                outputs: vec![STEAM_ALLOY_SMELTER_OUTPUT],
                insert_rules: vec![],
                menu: Some("gtceu:machine_3".to_owned()),
            },
        );
        // The pump holds no items — GTM's pump carries no item slots, only its
        // cache tank — so its container is empty and its screen is the
        // zero-slot `machine_0`: the two tank gauges and nothing else.
        r.block_container(
            &pump_block,
            ModContainer {
                slots: 0,
                faces: std::array::from_fn(|_| vec![]),
                inputs: vec![],
                outputs: vec![],
                insert_rules: vec![],
                menu: Some("gtceu:machine_0".to_owned()),
            },
        );

        // `native_block_entity_fluids`: the boiler's water + steam tanks and
        // the turbine's steam + distilled water, as `IO.IN`/`IO.OUT`.
        let mut boiler_tanks = ModFluidTanks::default();
        boiler_tanks.tanks = vec![WATER_TANK_MB, STEAM_TANK_MB];
        boiler_tanks.faces = std::array::from_fn(|_| all(2));
        boiler_tanks.inputs = vec![BOILER_WATER];
        boiler_tanks.outputs = vec![BOILER_STEAM];
        r.block_fluids(&boiler_block, boiler_tanks);
        let mut turbine_tanks = ModFluidTanks::default();
        turbine_tanks.tanks = vec![TURBINE_STEAM_TANK_MB, TURBINE_OUTPUT_TANK_MB];
        turbine_tanks.faces = std::array::from_fn(|_| all(2));
        turbine_tanks.inputs = vec![TURBINE_STEAM];
        turbine_tanks.outputs = vec![TURBINE_WATER];
        r.block_fluids(&turbine_block, turbine_tanks);
        let mut steam_macerator_tanks = ModFluidTanks::default();
        steam_macerator_tanks.tanks = vec![STEAM_MACERATOR_TANK_MB];
        steam_macerator_tanks.faces = std::array::from_fn(|_| all(1));
        steam_macerator_tanks.inputs = vec![STEAM_MACERATOR_STEAM];
        steam_macerator_tanks.outputs = vec![];
        r.block_fluids(&steam_macerator_block, steam_macerator_tanks);
        let mut steam_alloy_smelter_tanks = ModFluidTanks::default();
        steam_alloy_smelter_tanks.tanks = vec![STEAM_ALLOY_SMELTER_TANK_MB];
        steam_alloy_smelter_tanks.faces = std::array::from_fn(|_| all(1));
        steam_alloy_smelter_tanks.inputs = vec![STEAM_ALLOY_SMELTER_STEAM];
        steam_alloy_smelter_tanks.outputs = vec![];
        r.block_fluids(&steam_alloy_smelter_block, steam_alloy_smelter_tanks);
        // The pump's two tanks: the family's steam input and GTM's pump-cache
        // water, `IO.OUT` — the water the pump pulls from the world and gives
        // to its output face.
        let mut pump_tanks = ModFluidTanks::default();
        pump_tanks.tanks = vec![PUMP_TANK_MB, PUMP_TANK_MB];
        pump_tanks.faces = std::array::from_fn(|_| all(2));
        pump_tanks.inputs = vec![PUMP_STEAM];
        pump_tanks.outputs = vec![PUMP_WATER];
        r.block_fluids(&pump_block, pump_tanks);

        // The five `registerSimpleSteamMachines` machines — extractor,
        // compressor, forge hammer, furnace and rock crusher — share the
        // steam macerator's shape: one input, one output, one 16-bucket tank.
        let steam_simple = [
            (STEAM_EXTRACTOR, "lp_steam_extractor"),
            (STEAM_COMPRESSOR, "lp_steam_compressor"),
            (STEAM_FORGE_HAMMER, "lp_steam_forge_hammer"),
            (STEAM_FURNACE, "lp_steam_furnace"),
            (STEAM_ROCK_CRUSHER, "lp_steam_rock_crusher"),
        ];
        for (block, name) in steam_simple {
            let entity = r.block_entity_type(name).blocks(&[block]).build();
            let _ = r.block_entity_part(&entity, MachinePart);
            let block_key = r.block_key(block);
            r.block_container(
                &block_key,
                ModContainer {
                    slots: 2,
                    faces: std::array::from_fn(|_| all(2)),
                    inputs: vec![SIMPLE_STEAM_INPUT],
                    outputs: vec![SIMPLE_STEAM_OUTPUT],
                    insert_rules: vec![],
                    menu: Some("gtceu:machine_2".to_owned()),
                },
            );
            let mut tanks = ModFluidTanks::default();
            tanks.tanks = vec![SIMPLE_STEAM_TANK_MB];
            tanks.faces = std::array::from_fn(|_| all(1));
            tanks.inputs = vec![SIMPLE_STEAM_TANK];
            tanks.outputs = vec![];
            r.block_fluids(&block_key, tanks);
        }

        // `native_block_entity_energy` (API 142): the turbine emits one LV amp
        // and the macerator receives one; both are `V[LV] * 64` = 2,048 EU.
        r.block_energy(
            &turbine_block,
            ModEnergyBuffer {
                capacity: TURBINE_CAPACITY,
                max_insert: 0,
                max_extract: TURBINE_MAX_TRANSFER,
                insert_faces: [false; 6],
                extract_faces: [true; 6],
            },
        );
        r.block_energy(
            &macerator_block,
            ModEnergyBuffer {
                capacity: MACERATOR_CAPACITY,
                max_insert: TURBINE_MAX_TRANSFER,
                max_extract: 0,
                insert_faces: [true; 6],
                extract_faces: [false; 6],
            },
        );
        r.block_energy(
            &mixer_block,
            ModEnergyBuffer {
                capacity: MIXER_CAPACITY,
                max_insert: TURBINE_MAX_TRANSFER,
                max_extract: 0,
                insert_faces: [true; 6],
                extract_faces: [false; 6],
            },
        );

        // The machine screens: one menu type per container slot count, and a
        // screen factory for each, drawing the gauges and progress bars.
        machine_ui::register(r);

        // The ore veins: GTM's two overworld veins as native feature types,
        // attached to the overworld biomes' underground_ores step.
        worldgen::register(r);
    }

    /// `/gtceu status|take|fill`: the readout, the output pickup and the
    /// harness fill. Sunrise binds one executor per usage, so each carries its
    /// own body instead of a central dispatcher.
    fn register_commands(
        &self,
        _: &mut dyn ServerHost,
        event: &mut mod_api::RegisterCommandsEvent<'_>,
    ) {
        event.commands.push(
            Command::new("gtceu status <pos:block_pos> [tag:word]").executes(
                |host, _source, invocation| {
                    let Some(pos) = block_pos(invocation) else {
                        return Ok(0);
                    };
                    let Some(level) = command_level(host, invocation) else {
                        return Ok(0);
                    };
                    let tag = argument_text(invocation, "tag").unwrap_or_default();
                    let line = status_text(host, level, pos, &tag);
                    feedback(host, line);
                    Ok(1)
                },
            ),
        );
        event
            .commands
            .push(Command::new("gtceu take <pos:block_pos>").executes(
                |host, source, invocation| {
                    let Some(pos) = block_pos(invocation) else {
                        return Ok(0);
                    };
                    let Some(level) = command_level(host, invocation) else {
                        return Ok(0);
                    };
                    let player = match source {
                        mod_api::CommandSource::Player { player, .. } => Some(*player),
                        _ => None,
                    };
                    let line = take_output(host, level, pos, player);
                    feedback(host, line);
                    Ok(1)
                },
            ));
        event.commands.push(
            Command::new("gtceu fill <pos:block_pos> <amount:integer>").executes(
                |host, _source, invocation| {
                    let Some(pos) = block_pos(invocation) else {
                        return Ok(0);
                    };
                    let Some(amount) = argument_int(invocation, "amount") else {
                        return Ok(0);
                    };
                    let Some(level) = command_level(host, invocation) else {
                        return Ok(0);
                    };
                    let line = fill_tank(host, level, pos, amount);
                    feedback(host, line);
                    Ok(1)
                },
            ),
        );
    }

    /// A right click on a machine: insert fuel or ore, or read the machine.
    fn right_click_block(&self, host: HostSide, event: &mut RightClickBlockEvent<'_>) -> Flow {
        let HostSide::Server(host) = host else {
            return Flow::Continue;
        };
        if event.cancelled {
            return Flow::Continue;
        }
        let pos = event.click.pos;
        let Some(dimension) = dimension_id(event.click.dimension) else {
            return Flow::Continue;
        };
        let Some(level) = host.level(&dimension) else {
            return Flow::Continue;
        };
        let Some(name) = block_at(host, level, pos) else {
            return Flow::Continue;
        };
        // The click's gesture splits on the sneak flag and the hand. Sneaking
        // with an item in hand is the engine's, as in vanilla: the held block
        // places against the clicked face, a machine's faces included. Sneaking
        // with an empty hand is the inspect gesture — the status line, and the
        // only click that shows it. Every other click is a plain use: the
        // screen opens, accepted items go in by hand, and the tools act.
        let sneaking = host
            .player(event.click.player)
            .and_then(|p| p.is_secondary_use_active(host))
            == Some(true);
        if !is_machine(&name) {
            // A pipe is not claimed when an item is in hand: a pipe in hand
            // places against a pipe face through the engine's own placement,
            // and a bucket's water is the engine's own — `BucketItem` has no
            // `useOn`, so the block click passes and the bucket empties by its
            // `Item.use` ray, a separate packet no claim here gates. The
            // pipe's own tank is untouched either way.
            if (name == PIPE_SMALL || name == PIPE_NORMAL)
                && event.click.stack.is_none()
                && sneaking
            {
                let Some(player) = host.player(event.click.player) else {
                    return Flow::Continue;
                };
                let line = status_text(host, level, pos, "");
                let _ = player.action_bar(host, Text::literal(line));
                event.cancelled = true;
                *event.cancellation_result = InteractionResult::SuccessServer;
                return Flow::Cancel;
            }
            return Flow::Continue;
        }
        if sneaking {
            if event.click.stack.is_some() {
                return Flow::Continue;
            }
            let Some(player) = host.player(event.click.player) else {
                return Flow::Continue;
            };
            let line = status_text(host, level, pos, "");
            let _ = player.action_bar(host, Text::literal(line));
            event.cancelled = true;
            *event.cancellation_result = InteractionResult::SuccessServer;
            return Flow::Cancel;
        }
        // Claim the click: the item is not placed against the machine and no
        // block use runs, as the retired helper cancelling the hook did.
        event.cancelled = true;
        *event.cancellation_result = InteractionResult::SuccessServer;

        let Some(player) = host.player(event.click.player) else {
            return Flow::Cancel;
        };
        let Some(held) = event.click.stack.cloned() else {
            // An empty-hand click opens the machine's screen, as a chest opens
            // on use; a machine without a menu stays silent.
            open_screen(host, level, pos, player);
            return Flow::Cancel;
        };
        let held_id = item_id(host, held.item());
        // GT's hand tools act on the machine instead of inserting into it:
        // the wrench turns its facing one step (`BlockRotatingBehavior`),
        // the hand-tool hammers toggle whether it works. The mining hammer
        // digs and is no machine tool, and the forge hammer machine's own
        // block item ends in `_hammer` without being one — both are excluded;
        // the reported idle-halt with a forge hammer in hand was that last
        // slip matching the suffix alone.
        if held_id.ends_with("_wrench") {
            let facing = level
                .block_property(host, pos, FACING)
                .unwrap_or("north")
                .to_owned();
            let next = match facing.as_str() {
                "north" => "east",
                "east" => "south",
                "south" => "west",
                _ => "north",
            };
            let _ = level.set_block_property(
                host,
                pos,
                FACING,
                next,
                BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS,
            );
            let _ = player.action_bar(
                host,
                Text::literal(format!("Turned the {name} to face {next}")),
            );
            return Flow::Cancel;
        }
        if held_id.ends_with("_hammer")
            && !held_id.ends_with("_mining_hammer")
            && !is_machine(&held_id)
        {
            // GT's `setActive`: the halt lives in the machine's saved data, so
            // it survives the ticks that would otherwise rewrite the status
            // property from the machine's internal state.
            if let Some(mut data) = entity_data(host, level, pos) {
                let active = read_active(&data);
                write_int(&mut data, KEY_ACTIVE, i32::from(!active));
                merge_data(host, level, pos, data);
                if active {
                    switch_status(host, level, pos, false);
                }
                let state = if active { "idle" } else { "working" };
                let _ =
                    player.action_bar(host, Text::literal(format!("The {name} is now {state}")));
            }
            return Flow::Cancel;
        }
        match name.as_str() {
            BOILER => {
                // A water bucket fills the boiler's water tank and comes back
                // empty; every other held item opens the boiler's screen, and
                // fuel goes in through the screen's fuel slot, as GT's solid
                // boiler takes no item by hand but its water.
                if held_id == WATER_BUCKET_ITEM {
                    let moved = fill_boiler_water(host, level, pos, player, event.click.hand);
                    if moved > 0 {
                        say(
                            host,
                            player,
                            format!("Filled the {name} with {moved} mB of water"),
                        );
                    } else {
                        say(host, player, format!("The {name}'s water tank is full"));
                    }
                    return Flow::Cancel;
                }
                open_screen(host, level, pos, player);
            }
            MACERATOR => {
                let id = item_id(host, held.item());
                let moved = if macerator_output(&id).is_some() {
                    insert(
                        host,
                        level,
                        pos,
                        MACERATOR_INPUT,
                        player,
                        event.click.hand,
                        &held,
                    )
                } else {
                    0
                };
                if moved > 0 {
                    say(
                        host,
                        player,
                        format!("Inserted {id} x{moved} into the {name}"),
                    );
                } else {
                    open_screen(host, level, pos, player);
                }
            }
            MIXER => {
                let id = item_id(host, held.item());
                // The first input slot that takes it, else the second: GT's
                // mixer sorts its inputs across its slots by content.
                let mut moved = 0;
                if id == COPPER_DUST_ITEM || id == TIN_DUST_ITEM {
                    moved = insert(
                        host,
                        level,
                        pos,
                        MIXER_INPUT_A,
                        player,
                        event.click.hand,
                        &held,
                    );
                    if moved == 0 {
                        moved = insert(
                            host,
                            level,
                            pos,
                            MIXER_INPUT_B,
                            player,
                            event.click.hand,
                            &held,
                        );
                    }
                }
                if moved > 0 {
                    say(
                        host,
                        player,
                        format!("Inserted {id} x{moved} into the {name}"),
                    );
                } else {
                    open_screen(host, level, pos, player);
                }
            }
            STEAM_MACERATOR => {
                let id = item_id(host, held.item());
                let moved = if macerator_output(&id).is_some() {
                    insert(
                        host,
                        level,
                        pos,
                        STEAM_MACERATOR_INPUT,
                        player,
                        event.click.hand,
                        &held,
                    )
                } else {
                    0
                };
                if moved > 0 {
                    say(
                        host,
                        player,
                        format!("Inserted {id} x{moved} into the {name}"),
                    );
                } else {
                    open_screen(host, level, pos, player);
                }
            }
            STEAM_ALLOY_SMELTER => {
                let id = item_id(host, held.item());
                // The first input slot that takes it, else the second: GT's
                // alloy smelter sorts its inputs across its slots by content,
                // as the mixer's does.
                let mut moved = 0;
                if id == COPPER_DUST_ITEM
                    || id == COPPER_INGOT_ITEM
                    || id == TIN_DUST_ITEM
                    || id == TIN_INGOT_ITEM
                {
                    moved = insert(
                        host,
                        level,
                        pos,
                        STEAM_ALLOY_SMELTER_INPUT_A,
                        player,
                        event.click.hand,
                        &held,
                    );
                    if moved == 0 {
                        moved = insert(
                            host,
                            level,
                            pos,
                            STEAM_ALLOY_SMELTER_INPUT_B,
                            player,
                            event.click.hand,
                            &held,
                        );
                    }
                }
                if moved > 0 {
                    say(
                        host,
                        player,
                        format!("Inserted {id} x{moved} into the {name}"),
                    );
                } else {
                    open_screen(host, level, pos, player);
                }
            }
            STEAM_EXTRACTOR | STEAM_COMPRESSOR | STEAM_FORGE_HAMMER | STEAM_FURNACE
            | STEAM_ROCK_CRUSHER => {
                let id = item_id(host, held.item());
                let moved = if simple_steam_recipe(&name, &id).is_some() {
                    insert(
                        host,
                        level,
                        pos,
                        SIMPLE_STEAM_INPUT,
                        player,
                        event.click.hand,
                        &held,
                    )
                } else {
                    0
                };
                if moved > 0 {
                    say(
                        host,
                        player,
                        format!("Inserted {id} x{moved} into the {name}"),
                    );
                } else {
                    open_screen(host, level, pos, player);
                }
            }
            // A machine without a hand-use of its own (the turbine): the
            // screen opens if it has one, and silence is the honest answer
            // otherwise — the status line is the sneak click's now.
            _ => open_screen(host, level, pos, player),
        }
        Flow::Cancel
    }

    /// After every level tick: push steam and EU into the neighbouring machine.
    /// A block entity is out of the world during its own tick, so this is the
    /// only point where both ends of the transfer can be read and written.
    fn level_tick_post(&self, host: HostSide, event: &mut mod_api::LevelTickPostEvent) {
        let HostSide::Server(host) = host else {
            return;
        };
        let level = event.level;
        let dimension = level.dimension_id().to_owned();
        let queued = {
            let mut queue = PUSH.lock().unwrap_or_else(|poison| poison.into_inner());
            std::mem::take(&mut *queue)
        };
        if queued.is_empty() {
            return;
        }
        let mut later = Vec::new();
        for (dim, pos, push) in queued {
            if dim != dimension {
                later.push((dim, pos, push));
                continue;
            }
            match push {
                Push::Steam => push_steam(host, level, pos),
                Push::Energy => push_energy(host, level, pos),
                Push::Pipe => push_pipe(host, level, pos),
            }
        }
        if !later.is_empty() {
            PUSH.lock()
                .unwrap_or_else(|poison| poison.into_inner())
                .extend(later);
        }
    }
}

fn dimension_id(dimension: mod_api::LevelDimension) -> Option<String> {
    use mod_api::LevelDimension as L;
    match dimension {
        L::Overworld => Some("minecraft:overworld".to_owned()),
        L::Nether => Some("minecraft:the_nether".to_owned()),
        L::End => Some("minecraft:the_end".to_owned()),
        L::Custom(_) => None,
    }
}

fn item_id(host: &dyn mod_api::Host, item: ItemKey) -> String {
    item.id(host).map(str::to_owned).unwrap_or_default()
}

/// The level a command executes in, after `execute in`.
fn command_level(
    host: &mut dyn ServerHost,
    invocation: &mod_api::CommandInvocation,
) -> Option<LevelRef> {
    let dimension = invocation.dimension.id(host)?;
    host.level(dimension)
}

fn invocation_argument<'a>(
    invocation: &'a mod_api::CommandInvocation,
    name: &str,
) -> Option<&'a CommandArgumentValue> {
    invocation
        .arguments
        .iter()
        .find(|argument| argument.name == name)
        .map(|argument| &argument.value)
}

fn block_pos(invocation: &mod_api::CommandInvocation) -> Option<[i32; 3]> {
    match invocation_argument(invocation, "pos") {
        Some(CommandArgumentValue::BlockPos(pos)) => Some(*pos),
        _ => None,
    }
}

fn argument_int(invocation: &mod_api::CommandInvocation, name: &str) -> Option<i32> {
    match invocation_argument(invocation, name) {
        Some(CommandArgumentValue::Integer(value)) => Some(*value),
        _ => None,
    }
}

fn argument_text(invocation: &mod_api::CommandInvocation, name: &str) -> Option<String> {
    match invocation_argument(invocation, name) {
        Some(CommandArgumentValue::String(value)) => Some(value.clone()),
        _ => None,
    }
}

fn feedback(host: &mut dyn ServerHost, line: String) {
    let _ = host.commands().feedback(Text::literal(line), false);
}

/// The engine's fuel value (`minecraft:cooking_fuel.burn_time`), 0 if none.
fn fuel_burn_time(host: &dyn mod_api::Host, stack: &ItemStack) -> u32 {
    host.item_burn_time(stack.item())
        .unwrap_or(0)
        .max(0)
        .try_into()
        .unwrap_or(0)
}

/// Open the machine's screen for a click that inserted nothing, as a chest
/// opens on use whatever it is handed. A machine without a menu (the turbine)
/// stays silent: the status line is the sneak click's now, on pipes and
/// machines alike.
fn open_screen(host: &mut dyn ServerHost, level: LevelRef, pos: [i32; 3], player: PlayerRef) {
    if let Some(entity) = host.block_entity(level, pos) {
        let _ = player.open_menu(host, entity);
    }
}

fn say(host: &mut dyn ServerHost, player: PlayerRef, line: String) {
    let _ = player.action_bar(host, Text::literal(line));
}

// ---------------------------------------------------------------------------
// The machine part: placement, ticking and the two block-entity capabilities
// ---------------------------------------------------------------------------

/// The part every machine block and block entity shares. A Part is attached to
/// one block entity type, so the block and its entity ask the same object.
#[derive(Clone, Copy)]
struct MachinePart;

#[mod_api::sunrise_part]
impl BlockPart for MachinePart {
    /// A placed machine faces the player, as GT's `setPlacedBy` gives it:
    /// `Direction.fromYRot(yaw).getOpposite()`. A non-player placement source
    /// faces north.
    fn state_for_placement(
        &self,
        level: mod_api::LevelSide<'_>,
        event: &mut StateForPlacementEvent<'_>,
    ) -> Option<Option<BlockState>> {
        let yaw = match &event.context.source {
            mod_api::PlacementSource::Player { yaw, .. } => *yaw,
            _ => 0.0,
        };
        let facing = facing_for_yaw(yaw);
        // The level's state builder, whichever side asked.
        match level {
            mod_api::LevelSide::Server(level) | mod_api::LevelSide::Client(level) => level
                .state_with_property(event.state, FACING, facing)
                .map(Some),
        }
    }
}

#[mod_api::sunrise_part]
impl BlockEntityPart for MachinePart {
    /// One server tick of a machine. The Part's subscription to this hook is
    /// what makes the three machine types tick; Sunrise has no separate
    /// "does this block tick" declaration.
    fn block_entity_tick(&self, event: &mut BlockEntityTickEvent<'_>) {
        let id = event.subject.with_view(|view| view.id().to_owned());
        match id.as_deref() {
            Some(BOILER) => tick_boiler(&mut event.subject),
            Some(TURBINE) => tick_turbine(&mut event.subject),
            Some(MACERATOR) => tick_macerator(&mut event.subject),
            Some(MIXER) => tick_mixer(&mut event.subject),
            Some(STEAM_MACERATOR) => tick_steam_macerator(&mut event.subject),
            Some(STEAM_ALLOY_SMELTER) => tick_steam_alloy_smelter(&mut event.subject),
            Some(STEAM_EXTRACTOR) => tick_steam_simple(&mut event.subject, STEAM_EXTRACTOR),
            Some(STEAM_COMPRESSOR) => tick_steam_simple(&mut event.subject, STEAM_COMPRESSOR),
            Some(STEAM_FORGE_HAMMER) => tick_steam_simple(&mut event.subject, STEAM_FORGE_HAMMER),
            Some(STEAM_FURNACE) => tick_steam_simple(&mut event.subject, STEAM_FURNACE),
            Some(STEAM_ROCK_CRUSHER) => tick_steam_simple(&mut event.subject, STEAM_ROCK_CRUSHER),
            Some(PUMP) => tick_pump(&mut event.subject),
            _ => {}
        }
        // The menu's live values: the machine's progress, duration and tank or
        // buffer, as the three data slots its menu type declares. The turbine
        // declares no menu and syncs nothing.
        if let Some(id) = id.as_deref() {
            sync_ui_data(&mut event.subject, id);
        }
    }
}

/// The pipe's six sides, in bit order, each with the blockstate property its
/// multipart arms condition on — the engine's own `direction_prop` names.
const PIPE_SIDES: [(Direction, &str); 6] = [
    (Direction::Down, "down"),
    (Direction::Up, "up"),
    (Direction::North, "north"),
    (Direction::South, "south"),
    (Direction::West, "west"),
    (Direction::East, "east"),
];

/// The blocks a pipe side joins: the other pipe, and every block with a fluid
/// handler — GTM's `FluidPipeBlockEntity.canAttachTo` attaches a side to a
/// neighbour with an adjacent fluid handler (`GTTransferUtils
/// .hasAdjacentFluidHandler`), pipe-to-pipe joining being the net's own, and
/// the port's handler blocks are exactly the boiler, the turbine, the eight
/// steam machines and the pump (its water tank is the handler GTM's pump
/// carries on its output face). Same list as
/// `data/gtceu/tags/block/pipe_connections.json`.
const PIPE_JOIN_BLOCKS: [&str; 12] = [
    PIPE_SMALL,
    PIPE_NORMAL,
    BOILER,
    TURBINE,
    STEAM_MACERATOR,
    STEAM_ALLOY_SMELTER,
    STEAM_EXTRACTOR,
    STEAM_COMPRESSOR,
    STEAM_FORGE_HAMMER,
    STEAM_FURNACE,
    STEAM_ROCK_CRUSHER,
    PUMP,
];

/// The pipe's connection states, computed the way GTM computes them: in the
/// mod's own code, not from the engine's `connects_to` pass, which this engine
/// build resolves unreliably for content blocks (the tag compiles and the
/// headless tests pass, but in world the direction properties do not follow
/// it). Every pipe tick compares the six neighbour lookups against the
/// blockstate's direction properties and writes only the sides that disagree,
/// so neither a missing arm nor an engine rewrite can leave a stale state;
/// the multipart blockstate then draws or drops the arm per property.
fn pipe_connections(host: &mut dyn ServerHost, level: LevelRef, pos: [i32; 3]) {
    let mut mask = 0u8;
    for (bit, (face, _)) in PIPE_SIDES.iter().enumerate() {
        let normal = face.normal();
        let target = [pos[0] + normal[0], pos[1] + normal[1], pos[2] + normal[2]];
        let joined = block_at(host, level, target)
            .as_deref()
            .is_some_and(|id| PIPE_JOIN_BLOCKS.contains(&id));
        if joined {
            mask |= 1 << bit;
        }
    }
    for (bit, (_, prop)) in PIPE_SIDES.iter().enumerate() {
        let want = (mask >> bit) & 1 == 1;
        let have = level
            .block_property(host, pos, prop)
            .is_some_and(|value| value == "true");
        if want != have {
            let _ = level.set_block_property(
                host,
                pos,
                prop,
                if want { "true" } else { "false" },
                BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS,
            );
        }
    }
}

/// The pipe's part: no placement facing (a pipe has no `facing`), and one
/// subscription that keeps the pipe's connection states and queues its export
/// pass every tick — the export pass itself runs at `level_tick_post`, after
/// every machine's tick, on GT's five-tick cycle.
struct PipePart;

#[mod_api::sunrise_part]
impl BlockPart for PipePart {
    /// The pipe places as declared: one state, no properties to set.
    fn state_for_placement(
        &self,
        _level: mod_api::LevelSide<'_>,
        _event: &mut StateForPlacementEvent<'_>,
    ) -> Option<Option<BlockState>> {
        None
    }
}

#[mod_api::sunrise_part]
impl BlockEntityPart for PipePart {
    fn block_entity_tick(&self, event: &mut BlockEntityTickEvent<'_>) {
        let Some((pos, level)) = event
            .subject
            .with_view(|view| (view.position(), view.level()))
        else {
            return;
        };
        let host = event.subject.host();
        pipe_connections(host, level, pos);
        queue_push(level, pos, Push::Pipe);
    }
}

fn facing_for_yaw(yaw: f32) -> &'static str {
    // Vanilla: 0 is south, 90 west, 180 north, 270 east; the front is the opposite.
    let quarter = ((f64::from(yaw) / 90.0).round() as i32).rem_euclid(4);
    match quarter {
        0 => "north",
        1 => "east",
        2 => "south",
        _ => "west",
    }
}

/// The machine's live display values, as the three data slots its menu type
/// declares: `[progress, duration, tank-or-buffer]` for the workable machines,
/// `[water, steam, temperature]` for the boiler and `[water, steam, cycle]`
/// for the pump, so an open screen reads them each frame. The turbine declares
/// no menu and syncs nothing.
fn sync_ui_data(scope: &mut mod_api::BlockEntityScope<'_>, id: &str) {
    // The five simple steam machines run recipes of 400 to 800 ticks, so the
    // bar divides by the running recipe's duration, as the status line reads
    // it — not by the longest table entry. No input that matches: the machine
    // holds no progress, so the fallback duration never shows a fill.
    let simple_duration: Option<i32> = if matches!(
        id,
        STEAM_EXTRACTOR
            | STEAM_COMPRESSOR
            | STEAM_FORGE_HAMMER
            | STEAM_FURNACE
            | STEAM_ROCK_CRUSHER
    ) {
        let input = scope
            .with_view(|view| {
                view.item_slot(SIMPLE_STEAM_INPUT as u32)
                    .and_then(|slot| slot.to_owned())
            })
            .flatten();
        input
            .and_then(|stack| {
                let host = scope.host();
                simple_steam_recipe(id, &item_id(host, stack.item()))
            })
            .map(|recipe| recipe.duration as i32)
    } else {
        None
    };
    // `with_view` lends `None` where the entity is gone; the closure's own
    // `None` marks a machine with no menu (the turbine). Flatten both.
    let data: Option<[i32; 3]> = scope
        .with_view(|view| match id {
            BOILER => Some({
                let tanks = read_tanks(view.nbt(), 2);
                [
                    tank_amount(&tanks, BOILER_WATER, WATER),
                    tank_amount(&tanks, BOILER_STEAM, STEAM),
                    read_int(view.nbt(), KEY_TEMPERATURE).max(0),
                ]
            }),
            MACERATOR => Some([
                read_int(view.nbt(), KEY_PROGRESS).max(0),
                MACERATOR_DURATION as i32,
                read_int(view.nbt(), KEY_ENERGY).max(0),
            ]),
            MIXER => Some([
                read_int(view.nbt(), KEY_PROGRESS).max(0),
                MIXER_DURATION as i32,
                read_int(view.nbt(), KEY_ENERGY).max(0),
            ]),
            STEAM_MACERATOR => Some(steam_machine_data(view, STEAM_MACERATOR_DURATION as i32)),
            STEAM_ALLOY_SMELTER => Some(steam_machine_data(
                view,
                STEAM_ALLOY_SMELTER_DURATION as i32,
            )),
            STEAM_EXTRACTOR | STEAM_COMPRESSOR | STEAM_FORGE_HAMMER | STEAM_FURNACE
            | STEAM_ROCK_CRUSHER => Some(steam_machine_data(
                view,
                simple_duration.unwrap_or(SIMPLE_STEAM_MAX_DURATION as i32),
            )),
            PUMP => Some({
                let tanks = read_tanks(view.nbt(), 2);
                [
                    tank_amount(&tanks, PUMP_WATER, WATER),
                    tank_amount(&tanks, PUMP_STEAM, STEAM),
                    read_int(view.nbt(), KEY_PUMP_TICKS).max(0) % PUMP_CYCLE_TICKS as i32,
                ]
            }),
            _ => None,
        })
        .flatten();
    let Some(data) = data else {
        return;
    };
    let Some(entity) = scope.with_view(|view| view.handle()) else {
        return;
    };
    let host = scope.host();
    // The entity's data slots are the menu's open-time snapshot source: the
    // explicit sizing writer, since the per-slot writer refuses slots the
    // entity never sized and the menu type's declaration does not size them.
    let values: Vec<i32> = data.to_vec();
    let _ = entity.set_data_slots(host, values);
    // The live channel: writing the entity's slots issues no notification, so
    // publish each value to every viewer's open menu, whose `set_data_slot`
    // sends the change to the client.
    if let Some(viewers) = entity.viewers(host) {
        for viewer in viewers {
            if let Some(menu) = viewer.container_menu(host) {
                for (slot, value) in data.iter().enumerate() {
                    let _ = menu.set_data_slot(host, slot, *value);
                }
            }
        }
    }
}

/// A steam machine's three display values: its progress, its recipe's doubled
/// duration and its tank's steam.
fn steam_machine_data(view: mod_api::BlockEntityView<'_>, duration: i32) -> [i32; 3] {
    let tanks = read_tanks(view.nbt(), 1);
    [
        read_int(view.nbt(), KEY_PROGRESS).max(0),
        duration,
        tank_amount(&tanks, 0, STEAM),
    ]
}

// ---------------------------------------------------------------------------
// The LP steam pump
// ---------------------------------------------------------------------------

/// The pump's tick, GTM's `PumpMachine.update`: on the eighty-tick cycle it
/// spends the water block below for a bucket into the cache — GTM drains the
/// source and sets the block to air — and every tick it gives the cache out to
/// the face the pump's `facing` names, `cache.exportToNearby`.
fn tick_pump(scope: &mut mod_api::BlockEntityScope<'_>) {
    let Some((pos, level, active)) =
        scope.with_view(|view| (view.position(), view.level(), read_active(view.nbt())))
    else {
        return;
    };
    let host = scope.host();
    // A halted pump does nothing and shows idle, as GT's `setActive(false)`.
    if !active {
        switch_status(host, level, pos, false);
        return;
    }
    let Some(mut data) = entity_data(host, level, pos) else {
        return;
    };
    let mut tanks = read_tanks(&data, 2);

    let steam = tank_amount(&tanks, PUMP_STEAM, STEAM);
    let water = tank_amount(&tanks, PUMP_WATER, WATER);
    let room = (PUMP_TANK_MB - water).max(0);
    let below = [pos[0], pos[1] - 1, pos[2]];
    let water_below = block_at(host, level, below).as_deref() == Some(WATER);
    // GTM's cycle: `getOffsetTimer() % getPumpingCycleLength() == 0` — eighty
    // ticks at LV, one pump per cycle (`pumpsPerCycle` = 80 / 80). Each pump
    // spends `V[LV] * 2` = 32 EU, which the family's 1 mB/EU reads as 32 mB of
    // steam, for one source block's 1000 mB of water.
    let ready =
        water_below && steam >= PUMP_STEAM_PER_OPERATION && room >= PUMP_WATER_PER_OPERATION;
    // The cycle advances only while the pump can pump: with no steam in the
    // tank — or no water below, or no room in the cache — the counter stands
    // still instead of counting world time, so the bar does not run dry of
    // supplies (reported). It resumes from where it stood when supply returns.
    let ticks = if ready {
        let t = read_int(&data, KEY_PUMP_TICKS) + 1;
        write_int(&mut data, KEY_PUMP_TICKS, t);
        t
    } else {
        read_int(&data, KEY_PUMP_TICKS).max(0)
    };
    if ready && ticks % PUMP_CYCLE_TICKS as i32 == 0 {
        // Spend the water block below, as GTM's `setBlockAndUpdate(pos, AIR)`.
        if let Some(air) = host.block_state_id("minecraft:air") {
            let _ = level.set_block(
                host,
                below,
                air,
                BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS,
            );
        }
        set_tank(
            &mut tanks,
            PUMP_WATER,
            WATER,
            water + PUMP_WATER_PER_OPERATION,
        );
        set_tank(
            &mut tanks,
            PUMP_STEAM,
            STEAM,
            steam - PUMP_STEAM_PER_OPERATION,
        );
    }
    write_tanks(&mut data, &tanks);
    merge_data(host, level, pos, data);

    // GTM's auto-output, every tick: the cache goes out the front face.
    push_pump_water(host, level, pos);

    // The pump shows working while it can pump — water below, steam in the
    // tank, room in the cache — not only on the cycle tick.
    switch_status(host, level, pos, ready);
}

/// The pump's auto-output, GTM's `cache.exportToNearby(getOutputFacingFluids())`:
/// the water in the cache goes out the face the pump's `facing` names, to a
/// pipe's tank or the boiler's water tank — the port's two water takers.
fn push_pump_water(host: &mut dyn ServerHost, level: LevelRef, pos: [i32; 3]) {
    if block_at(host, level, pos).as_deref() != Some(PUMP) {
        return;
    }
    let Some(mut from) = entity_data(host, level, pos) else {
        return;
    };
    let mut from_tanks = read_tanks(&from, 2);
    let have = tank_amount(&from_tanks, PUMP_WATER, WATER);
    if have <= 0 {
        return;
    }
    let Some(front) = front_face(host, level, pos) else {
        return;
    };
    let normal = front.normal();
    let target = [pos[0] + normal[0], pos[1] + normal[1], pos[2] + normal[2]];
    let target_id = block_at(host, level, target);
    let Some(mut to) = entity_data(host, level, target) else {
        return;
    };
    // The room each taker has: a pipe's tank when it is empty or holds water,
    // the boiler's water tank — GT's one input.
    let room = match target_id.as_deref() {
        Some(PIPE_SMALL) | Some(PIPE_NORMAL) => {
            let cap = if target_id.as_deref() == Some(PIPE_SMALL) {
                PIPE_SMALL_CAPACITY
            } else {
                PIPE_NORMAL_CAPACITY
            };
            let their = read_tanks(&to, 1);
            match their.first() {
                Some((Some(their_fluid), used)) if their_fluid == WATER => (cap - used).max(0),
                Some((None, _)) => cap,
                _ => return,
            }
        }
        Some(BOILER) => {
            let their = read_tanks(&to, 2);
            (WATER_TANK_MB - tank_amount(&their, BOILER_WATER, WATER)).max(0)
        }
        _ => return,
    };
    let moved = have.min(room);
    if moved <= 0 {
        return;
    }
    // Spend the cache and fill the taker, each one's whole tank list rewritten
    // so the pump's steam tank and the boiler's steam tank survive.
    set_tank(&mut from_tanks, PUMP_WATER, WATER, have - moved);
    write_tanks(&mut from, &from_tanks);
    merge_data(host, level, pos, from);
    match target_id.as_deref() {
        Some(PIPE_SMALL) | Some(PIPE_NORMAL) => {
            let mut to_tanks = read_tanks(&to, 1);
            let now = tank_amount(&to_tanks, 0, WATER) + moved;
            set_tank(&mut to_tanks, 0, WATER, now);
            write_tanks(&mut to, &to_tanks);
        }
        Some(BOILER) => {
            let mut to_tanks = read_tanks(&to, 2);
            let now = tank_amount(&to_tanks, BOILER_WATER, WATER) + moved;
            set_tank(&mut to_tanks, BOILER_WATER, WATER, now);
            write_tanks(&mut to, &to_tanks);
        }
        _ => {}
    }
    merge_data(host, level, target, to);
}

// ---------------------------------------------------------------------------
// The boiler
// ---------------------------------------------------------------------------

fn boiler_from(nbt: &Compound) -> Boiler {
    let tanks = read_tanks(nbt, 2);
    Boiler {
        temperature: read_int(nbt, KEY_TEMPERATURE).max(0) as u32,
        burn: read_int(nbt, KEY_BURN).max(0) as u32,
        burn_total: read_int(nbt, KEY_BURN_TOTAL).max(0) as u32,
        water_mb: tank_amount(&tanks, BOILER_WATER, WATER),
        steam_mb: tank_amount(&tanks, BOILER_STEAM, STEAM),
        ticks: read_int(nbt, KEY_TICKS).max(0) as u32,
        cooldown: read_int(nbt, KEY_COOLDOWN).max(0) as u32,
        dry: read_bool(nbt, KEY_DRY),
    }
    .clamped()
}

fn store_boiler(scope: &mut mod_api::BlockEntityScope<'_>, boiler: &Boiler) {
    let water = if boiler.water_mb > 0 {
        Some(WATER.to_owned())
    } else {
        None
    };
    let steam = if boiler.steam_mb > 0 {
        Some(STEAM.to_owned())
    } else {
        None
    };
    let tanks: [Tank; 2] = [
        (water, boiler.water_mb.clamp(0, WATER_TANK_MB)),
        (steam, boiler.steam_mb.clamp(0, STEAM_TANK_MB)),
    ];
    let _ = scope.with_view(|mut view| {
        set_int(&mut view, KEY_TEMPERATURE, boiler.temperature as i32);
        set_int(&mut view, KEY_BURN, boiler.burn as i32);
        set_int(&mut view, KEY_BURN_TOTAL, boiler.burn_total as i32);
        set_int(&mut view, KEY_TICKS, boiler.ticks as i32);
        set_int(&mut view, KEY_COOLDOWN, boiler.cooldown as i32);
        set_int(&mut view, KEY_DRY, i32::from(boiler.dry));
        let _ = view.set_nbt(KEY_FLUIDS.into(), Some(tanks_tag(&tanks)));
    });
}

/// One tick of the boiler: load the fuel slot when idle, heat, make steam.
fn tick_boiler(scope: &mut mod_api::BlockEntityScope<'_>) {
    let Some((mut boiler, fuel, pos, level, active)) = scope.with_view(|view| {
        (
            boiler_from(view.nbt()),
            view.item_slot(BOILER_FUEL as u32)
                .and_then(|slot| slot.to_owned()),
            view.position(),
            view.level(),
            read_active(view.nbt()),
        )
    }) else {
        return;
    };
    // A halted boiler does nothing and shows idle, as GT's `setActive(false)`.
    if !active {
        switch_status(scope.host(), level, pos, false);
        return;
    }
    // Ignite from the fuel slot when idle, and consume one as GT's
    // `StackUtil.shrinkForContainer` does: a container item (a lava bucket's
    // bucket) takes its place when the stack runs out.
    if !boiler.burning()
        && let Some(stack) = fuel.as_ref()
    {
        let burn = {
            let host = scope.host();
            burn_ticks_for(fuel_burn_time(host, stack))
        };
        if boiler.ignite(burn) {
            let next = {
                let host = scope.host();
                let remainder = host.item_crafting_remainder(stack);
                let left = stack.count().saturating_sub(1);
                if left > 0 {
                    let mut kept = stack.clone();
                    let _ = kept.set_count(left);
                    Some(kept)
                } else {
                    remainder
                }
            };
            let _ = scope.with_view(|mut view| view.set_item_slot(BOILER_FUEL as u32, next));
        }
    }
    let before = boiler;
    let step = boiler.tick();
    store_boiler(scope, &boiler);
    switch_status(scope.host(), level, pos, boiler.burning());
    if step.exploded {
        explode(scope.host(), level, pos);
        return;
    }
    if before.steam_mb != boiler.steam_mb {
        queue_push(level, pos, Push::Steam);
    }
}

/// `IExplosionMachine.doExplosion`: the block goes first, then the blast.
fn explode(host: &mut dyn ServerHost, level: LevelRef, pos: [i32; 3]) {
    if let Some(air) = host.block_state_id("minecraft:air") {
        let _ = level.set_block(
            host,
            pos,
            air,
            BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS,
        );
    }
    let center = [
        f64::from(pos[0]) + 0.5,
        f64::from(pos[1]) + 0.5,
        f64::from(pos[2]) + 0.5,
    ];
    let _ = level.explode(
        host,
        None,
        center,
        runtime::EXPLOSION_POWER,
        false,
        ExplosionInteraction::Block,
        ExplosionSettings::default(),
    );
}

// ---------------------------------------------------------------------------
// The steam turbine
// ---------------------------------------------------------------------------

fn turbine_from(nbt: &Compound) -> Turbine {
    let tanks = read_tanks(nbt, 2);
    Turbine {
        steam_mb: tank_amount(&tanks, TURBINE_STEAM, STEAM),
        energy: read_int(nbt, KEY_ENERGY),
        progress: read_int(nbt, KEY_PROGRESS).max(0) as u32,
        water_mb: tank_amount(&tanks, TURBINE_WATER, DISTILLED_WATER),
    }
    .clamped()
}

fn store_turbine(scope: &mut mod_api::BlockEntityScope<'_>, turbine: &Turbine) {
    let steam = if turbine.steam_mb > 0 {
        Some(STEAM.to_owned())
    } else {
        None
    };
    let water = if turbine.water_mb > 0 {
        Some(DISTILLED_WATER.to_owned())
    } else {
        None
    };
    let tanks: [Tank; 2] = [
        (steam, turbine.steam_mb.clamp(0, TURBINE_STEAM_TANK_MB)),
        (water, turbine.water_mb.clamp(0, TURBINE_OUTPUT_TANK_MB)),
    ];
    let _ = scope.with_view(|mut view| {
        set_int(&mut view, KEY_ENERGY, turbine.energy);
        set_int(&mut view, KEY_PROGRESS, turbine.progress as i32);
        let _ = view.set_nbt(KEY_FLUIDS.into(), Some(tanks_tag(&tanks)));
    });
}

/// One tick of the turbine: burn steam into energy, 32 EU a tick.
fn tick_turbine(scope: &mut mod_api::BlockEntityScope<'_>) {
    let Some((mut turbine, pos, level, active)) = scope.with_view(|view| {
        (
            turbine_from(view.nbt()),
            view.position(),
            view.level(),
            read_active(view.nbt()),
        )
    }) else {
        return;
    };
    // A halted turbine does nothing and shows idle, as GT's `setActive(false)`.
    if !active {
        switch_status(scope.host(), level, pos, false);
        return;
    }
    let _ = turbine.tick();
    store_turbine(scope, &turbine);
    switch_status(scope.host(), level, pos, turbine.running());
    if turbine.energy > 0 {
        queue_push(level, pos, Push::Energy);
    }
}

// ---------------------------------------------------------------------------
// The macerator
// ---------------------------------------------------------------------------

fn macerator_from(nbt: &Compound) -> Macerator {
    Macerator {
        energy: read_int(nbt, KEY_ENERGY),
        progress: read_int(nbt, KEY_PROGRESS).max(0) as u32,
    }
    .clamped()
}

fn store_macerator(scope: &mut mod_api::BlockEntityScope<'_>, macerator: &Macerator) {
    let _ = scope.with_view(|mut view| {
        set_int(&mut view, KEY_ENERGY, macerator.energy);
        set_int(&mut view, KEY_PROGRESS, macerator.progress as i32);
    });
}

/// The result key and count the recipe table knows for the input, and whether
/// its output fits beside what is already there.
fn macerator_result(
    host: &dyn mod_api::Host,
    input: Option<&ItemStack>,
    output: Option<&ItemStack>,
) -> Option<(ItemKey, u32)> {
    let stack = input?;
    let (result, count) = macerator_output(stack.item().id(host)?)?;
    let result_key = host.item_key(&Identifier::parse_namespaced(result)?)?;
    let limit = host.max_stack_size(result_key).unwrap_or(64);
    let fits = match output {
        None => true,
        Some(out) => out.item() == result_key && out.count() + count <= limit,
    };
    fits.then_some((result_key, count))
}

/// One tick of the macerator: spend 2 EU a tick for 400 ticks, then the
/// recipe's crushed ores out of one ore in.
fn tick_macerator(scope: &mut mod_api::BlockEntityScope<'_>) {
    let Some((input, output, mut macerator, pos, level, active)) = scope.with_view(|view| {
        (
            view.item_slot(MACERATOR_INPUT as u32)
                .and_then(|slot| slot.to_owned()),
            view.item_slot(MACERATOR_OUTPUT as u32)
                .and_then(|slot| slot.to_owned()),
            macerator_from(view.nbt()),
            view.position(),
            view.level(),
            read_active(view.nbt()),
        )
    }) else {
        return;
    };
    // A halted macerator does nothing and shows idle, as GT's `setActive(false)`.
    if !active {
        switch_status(scope.host(), level, pos, false);
        return;
    }
    let result = {
        let host = scope.host();
        macerator_result(host, input.as_ref(), output.as_ref())
    };
    let step = macerator.tick(result.is_some());
    if step == MaceratorStep::Finished
        && let Some(result) = result
    {
        finish_maceration(scope, input, output, result);
    }
    store_macerator(scope, &macerator);
    switch_status(scope.host(), level, pos, macerator.progress > 0);
}

fn finish_maceration(
    scope: &mut mod_api::BlockEntityScope<'_>,
    input: Option<ItemStack>,
    output: Option<ItemStack>,
    result: (ItemKey, u32),
) {
    let (result, count) = result;
    let limit = {
        let host = scope.host();
        host.max_stack_size(result).unwrap_or(64)
    };
    let merged = match output {
        Some(mut stack) => {
            let count = stack.count().saturating_add(count).min(limit);
            let _ = stack.set_count(count);
            Some(stack)
        }
        None => ItemStack::new(result, count.min(limit)),
    };
    let next_input = input.and_then(|stack| {
        let left = stack.count().saturating_sub(1);
        ItemStack::new(stack.item(), left)
    });
    let _ = scope.with_view(|mut view| {
        let _ = view.set_item_slot(MACERATOR_OUTPUT as u32, merged);
        // Unconditional: `None` clears the slot, so the last ore's consumption
        // cannot leave a phantom stack behind to recipe against forever.
        let _ = view.set_item_slot(MACERATOR_INPUT as u32, next_input);
    });
}

// ---------------------------------------------------------------------------
// The LV mixer
// ---------------------------------------------------------------------------

fn mixer_from(nbt: &Compound) -> Mixer {
    Mixer {
        energy: read_int(nbt, KEY_ENERGY),
        progress: read_int(nbt, KEY_PROGRESS).max(0) as u32,
    }
    .clamped()
}

fn store_mixer(scope: &mut mod_api::BlockEntityScope<'_>, mixer: &Mixer) {
    let _ = scope.with_view(|mut view| {
        set_int(&mut view, KEY_ENERGY, mixer.energy);
        set_int(&mut view, KEY_PROGRESS, mixer.progress as i32);
    });
}

/// The mixer's recipe for a pair of dust counts: the bronze recipe runs when
/// the two input slots hold at least three copper and one tin dust between
/// them, and the output slot has room for the four bronze dust it makes.
fn mixer_result(
    host: &dyn mod_api::Host,
    copper_dust: u32,
    tin_dust: u32,
    output: Option<&ItemStack>,
) -> Option<ItemKey> {
    mixer_output(copper_dust, tin_dust)?;
    let result_key = host.item_key(&Identifier::parse_namespaced(BRONZE_DUST_ITEM)?)?;
    let limit = host.max_stack_size(result_key).unwrap_or(64);
    let fits = match output {
        None => true,
        Some(out) => {
            item_id(host, out.item()) == BRONZE_DUST_ITEM
                && out.count() + MIXER_BRONZE_DUST <= limit
        }
    };
    fits.then_some(result_key)
}

/// How much copper and tin dust the two input slots hold between them, in
/// any arrangement — GT's mixer matches its recipe's inputs by content, not
/// by slot.
fn dust_counts(
    host: &dyn mod_api::Host,
    slot_a: Option<&ItemStack>,
    slot_b: Option<&ItemStack>,
) -> (u32, u32) {
    let mut copper = 0;
    let mut tin = 0;
    for stack in [slot_a, slot_b].into_iter().flatten() {
        match item_id(host, stack.item()).as_str() {
            COPPER_DUST_ITEM => copper += stack.count(),
            TIN_DUST_ITEM => tin += stack.count(),
            _ => {}
        }
    }
    (copper, tin)
}

/// One tick of the mixer: spend 8 EU a tick for 400 ticks — the bronze
/// recipe's `VA[ULV]` — then four bronze dust out of three copper and one
/// tin dust in.
fn tick_mixer(scope: &mut mod_api::BlockEntityScope<'_>) {
    let Some((slot_a, slot_b, output, mut mixer, pos, level, active)) = scope.with_view(|view| {
        (
            view.item_slot(MIXER_INPUT_A as u32)
                .and_then(|slot| slot.to_owned()),
            view.item_slot(MIXER_INPUT_B as u32)
                .and_then(|slot| slot.to_owned()),
            view.item_slot(MIXER_OUTPUT as u32)
                .and_then(|slot| slot.to_owned()),
            mixer_from(view.nbt()),
            view.position(),
            view.level(),
            read_active(view.nbt()),
        )
    }) else {
        return;
    };
    // A halted mixer does nothing and shows idle, as GT's `setActive(false)`.
    if !active {
        switch_status(scope.host(), level, pos, false);
        return;
    }
    let result = {
        let host = scope.host();
        let (copper, tin) = dust_counts(host, slot_a.as_ref(), slot_b.as_ref());
        mixer_result(host, copper, tin, output.as_ref())
    };
    let step = mixer.tick(result.is_some());
    if step == MaceratorStep::Finished
        && let Some(result) = result
    {
        finish_mixing(scope, slot_a, slot_b, output, result);
    }
    store_mixer(scope, &mixer);
    switch_status(scope.host(), level, pos, mixer.progress > 0);
}

// ---------------------------------------------------------------------------
// The LP steam macerator
// ---------------------------------------------------------------------------

fn steam_macerator_from(nbt: &Compound) -> SteamMacerator {
    let tanks = read_tanks(nbt, 1);
    SteamMacerator {
        steam_mb: tank_amount(&tanks, STEAM_MACERATOR_STEAM, STEAM),
        progress: read_int(nbt, KEY_PROGRESS).max(0) as u32,
    }
    .clamped()
}

fn store_steam_macerator(scope: &mut mod_api::BlockEntityScope<'_>, sm: &SteamMacerator) {
    let steam = if sm.steam_mb > 0 {
        Some(STEAM.to_owned())
    } else {
        None
    };
    let tanks: [Tank; 1] = [(steam, sm.steam_mb.clamp(0, STEAM_MACERATOR_TANK_MB))];
    let _ = scope.with_view(|mut view| {
        set_int(&mut view, KEY_PROGRESS, sm.progress as i32);
        let _ = view.set_nbt(KEY_FLUIDS.into(), Some(tanks_tag(&tanks)));
    });
}

/// One tick of the LP steam macerator: the tank pays two millibuckets a tick
/// for the doubled 800-tick duration, then the recipe's crushed ores out of
/// one ore.
fn tick_steam_macerator(scope: &mut mod_api::BlockEntityScope<'_>) {
    let Some((input, output, mut sm, pos, level, active)) = scope.with_view(|view| {
        (
            view.item_slot(STEAM_MACERATOR_INPUT as u32)
                .and_then(|slot| slot.to_owned()),
            view.item_slot(STEAM_MACERATOR_OUTPUT as u32)
                .and_then(|slot| slot.to_owned()),
            steam_macerator_from(view.nbt()),
            view.position(),
            view.level(),
            read_active(view.nbt()),
        )
    }) else {
        return;
    };
    // A halted steam macerator does nothing and shows idle, as GT's
    // `setActive(false)`; its venting cycle is not carried.
    if !active {
        switch_status(scope.host(), level, pos, false);
        return;
    }
    let result = {
        let host = scope.host();
        macerator_result(host, input.as_ref(), output.as_ref())
    };
    let step = sm.tick(result.is_some());
    if step == MaceratorStep::Finished
        && let Some(result) = result
    {
        finish_steam_maceration(scope, input, output, result);
    }
    store_steam_macerator(scope, &sm);
    switch_status(scope.host(), level, pos, sm.progress > 0);
}

/// Spend the recipe's one ore and put its crushed ores in the output, as
/// `finish_maceration` does for the electric machine's slots.
fn finish_steam_maceration(
    scope: &mut mod_api::BlockEntityScope<'_>,
    input: Option<ItemStack>,
    output: Option<ItemStack>,
    result: (ItemKey, u32),
) {
    let (result, count) = result;
    let limit = {
        let host = scope.host();
        host.max_stack_size(result).unwrap_or(64)
    };
    let merged = match output {
        Some(mut stack) => {
            let count = stack.count().saturating_add(count).min(limit);
            let _ = stack.set_count(count);
            Some(stack)
        }
        None => ItemStack::new(result, count.min(limit)),
    };
    let next_input = input.and_then(|stack| {
        let left = stack.count().saturating_sub(1);
        ItemStack::new(stack.item(), left)
    });
    let _ = scope.with_view(|mut view| {
        let _ = view.set_item_slot(STEAM_MACERATOR_OUTPUT as u32, merged);
        // Unconditional: `None` clears the slot, so the last ore's consumption
        // cannot leave a phantom stack behind to recipe against forever.
        let _ = view.set_item_slot(STEAM_MACERATOR_INPUT as u32, next_input);
    });
}

// ---------------------------------------------------------------------------
// The LP steam alloy smelter
// ---------------------------------------------------------------------------

fn steam_alloy_smelter_from(nbt: &Compound) -> SteamAlloySmelter {
    let tanks = read_tanks(nbt, 1);
    SteamAlloySmelter {
        steam_mb: tank_amount(&tanks, STEAM_ALLOY_SMELTER_STEAM, STEAM),
        progress: read_int(nbt, KEY_PROGRESS).max(0) as u32,
    }
    .clamped()
}

fn store_steam_alloy_smelter(scope: &mut mod_api::BlockEntityScope<'_>, sm: &SteamAlloySmelter) {
    let steam = if sm.steam_mb > 0 {
        Some(STEAM.to_owned())
    } else {
        None
    };
    let tanks: [Tank; 1] = [(steam, sm.steam_mb.clamp(0, STEAM_ALLOY_SMELTER_TANK_MB))];
    let _ = scope.with_view(|mut view| {
        set_int(&mut view, KEY_PROGRESS, sm.progress as i32);
        let _ = view.set_nbt(KEY_FLUIDS.into(), Some(tanks_tag(&tanks)));
    });
}

/// How much copper and tin the two input slots hold between them, in any
/// arrangement and in any of the dust/ingot forms — GTM registers all four
/// input-form variants of the bronze recipe, and the machine matches its
/// inputs by content, as the mixer's does.
fn alloy_counts(
    host: &dyn mod_api::Host,
    slot_a: Option<&ItemStack>,
    slot_b: Option<&ItemStack>,
) -> (u32, u32) {
    let mut copper = 0;
    let mut tin = 0;
    for stack in [slot_a, slot_b].into_iter().flatten() {
        match item_id(host, stack.item()).as_str() {
            COPPER_DUST_ITEM | COPPER_INGOT_ITEM => copper += stack.count(),
            TIN_DUST_ITEM | TIN_INGOT_ITEM => tin += stack.count(),
            _ => {}
        }
    }
    (copper, tin)
}

/// The alloy smelter's result for the inputs: GTM's bronze recipe, or None
/// when the inputs do not match or the output slot cannot take the quartet.
fn alloy_result(
    host: &dyn mod_api::Host,
    copper: u32,
    tin: u32,
    output: Option<&ItemStack>,
) -> Option<ItemKey> {
    alloy_smelter_output(copper, tin)?;
    let result_key = host.item_key(&Identifier::parse_namespaced(BRONZE_INGOT_ITEM)?)?;
    let limit = host.max_stack_size(result_key).unwrap_or(64);
    let fits = match output {
        None => true,
        Some(out) => {
            item_id(host, out.item()) == BRONZE_INGOT_ITEM
                && out.count() + ALLOY_SMELTER_BRONZE_INGOTS <= limit
        }
    };
    fits.then_some(result_key)
}

/// One tick of the LP steam alloy smelter: the tank pays sixteen millibuckets
/// a tick for the doubled 400-tick duration, then four bronze ingots out of
/// three copper and one tin.
fn tick_steam_alloy_smelter(scope: &mut mod_api::BlockEntityScope<'_>) {
    let Some((slot_a, slot_b, output, mut sm, pos, level, active)) = scope.with_view(|view| {
        (
            view.item_slot(STEAM_ALLOY_SMELTER_INPUT_A as u32)
                .and_then(|slot| slot.to_owned()),
            view.item_slot(STEAM_ALLOY_SMELTER_INPUT_B as u32)
                .and_then(|slot| slot.to_owned()),
            view.item_slot(STEAM_ALLOY_SMELTER_OUTPUT as u32)
                .and_then(|slot| slot.to_owned()),
            steam_alloy_smelter_from(view.nbt()),
            view.position(),
            view.level(),
            read_active(view.nbt()),
        )
    }) else {
        return;
    };
    // A halted smelter does nothing and shows idle, as GT's `setActive(false)`;
    // its venting cycle is not carried.
    if !active {
        switch_status(scope.host(), level, pos, false);
        return;
    }
    let result = {
        let host = scope.host();
        let (copper, tin) = alloy_counts(host, slot_a.as_ref(), slot_b.as_ref());
        alloy_result(host, copper, tin, output.as_ref())
    };
    let step = sm.tick(result.is_some());
    if step == MaceratorStep::Finished
        && let Some(result) = result
    {
        finish_alloy_smelting(scope, slot_a, slot_b, output, result);
    }
    store_steam_alloy_smelter(scope, &sm);
    switch_status(scope.host(), level, pos, sm.progress > 0);
}

/// Spend three copper and one tin from whichever slots hold them, in any of
/// the dust/ingot forms, and put the four bronze ingots in the output, as
/// `finish_mixing` does for the electric machine's slots.
fn finish_alloy_smelting(
    scope: &mut mod_api::BlockEntityScope<'_>,
    slot_a: Option<ItemStack>,
    slot_b: Option<ItemStack>,
    output: Option<ItemStack>,
    result: ItemKey,
) {
    let limit = {
        let host = scope.host();
        host.max_stack_size(result).unwrap_or(64)
    };
    let merged = match output {
        Some(mut stack) => {
            let count = stack
                .count()
                .saturating_add(ALLOY_SMELTER_BRONZE_INGOTS)
                .min(limit);
            let _ = stack.set_count(count);
            Some(stack)
        }
        None => ItemStack::new(result, ALLOY_SMELTER_BRONZE_INGOTS.min(limit)),
    };
    // Spend from whichever slot holds the metal, GT's alloy smelter matching
    // its inputs by content rather than slot; the host borrow ends here so
    // the slot writes below can take the scope mutably.
    let (next_a, next_b) = {
        let host = scope.host();
        let mut copper_left = ALLOY_SMELTER_COPPER;
        let mut tin_left = ALLOY_SMELTER_TIN;
        let mut spend = |stack: Option<ItemStack>| -> Option<ItemStack> {
            let stack = stack?;
            let id = item_id(host, stack.item());
            let take = match id.as_str() {
                COPPER_DUST_ITEM | COPPER_INGOT_ITEM => copper_left.min(stack.count()),
                TIN_DUST_ITEM | TIN_INGOT_ITEM => tin_left.min(stack.count()),
                _ => 0,
            };
            if id == COPPER_DUST_ITEM || id == COPPER_INGOT_ITEM {
                copper_left -= take;
            } else if id == TIN_DUST_ITEM || id == TIN_INGOT_ITEM {
                tin_left -= take;
            }
            let left = stack.count().saturating_sub(take);
            ItemStack::new(stack.item(), left)
        };
        (spend(slot_a), spend(slot_b))
    };
    let _ = scope.with_view(|mut view| {
        let _ = view.set_item_slot(STEAM_ALLOY_SMELTER_OUTPUT as u32, merged);
        // Unconditional, as the macerator's: a spent slot must clear, not
        // linger as a zero-count phantom.
        let _ = view.set_item_slot(STEAM_ALLOY_SMELTER_INPUT_A as u32, next_a);
        let _ = view.set_item_slot(STEAM_ALLOY_SMELTER_INPUT_B as u32, next_b);
    });
}

// ---------------------------------------------------------------------------
// The five simple steam machines — extractor, compressor, forge hammer,
// furnace and rock crusher
// ---------------------------------------------------------------------------

fn steam_simple_from(nbt: &Compound) -> SimpleSteamMachine {
    let tanks = read_tanks(nbt, 1);
    SimpleSteamMachine {
        steam_mb: tank_amount(&tanks, SIMPLE_STEAM_TANK, STEAM),
        progress: read_int(nbt, KEY_PROGRESS).max(0) as u32,
    }
    .clamped()
}

fn store_steam_simple(scope: &mut mod_api::BlockEntityScope<'_>, sm: &SimpleSteamMachine) {
    let steam = if sm.steam_mb > 0 {
        Some(STEAM.to_owned())
    } else {
        None
    };
    let tanks: [Tank; 1] = [(steam, sm.steam_mb.clamp(0, SIMPLE_STEAM_TANK_MB))];
    let _ = scope.with_view(|mut view| {
        set_int(&mut view, KEY_PROGRESS, sm.progress as i32);
        let _ = view.set_nbt(KEY_FLUIDS.into(), Some(tanks_tag(&tanks)));
    });
}

/// The machine's result for its input: a GTM recipe of the machine's table
/// the input stack can satisfy, with its output key, or None when nothing
/// matches or the output slot cannot take it.
fn simple_steam_result(
    host: &dyn mod_api::Host,
    machine: &str,
    input: Option<&ItemStack>,
    output: Option<&ItemStack>,
) -> Option<(ItemKey, SimpleSteamRecipe)> {
    let stack = input?;
    let recipe = simple_steam_recipe(machine, &item_id(host, stack.item()))
        .filter(|recipe| stack.count() >= recipe.input_count)?;
    let result_key = host.item_key(&Identifier::parse_namespaced(recipe.output)?)?;
    let limit = host.max_stack_size(result_key).unwrap_or(64);
    let fits = match output {
        None => true,
        Some(out) => {
            item_id(host, out.item()) == recipe.output && out.count() + recipe.output_count <= limit
        }
    };
    fits.then_some((result_key, recipe))
}

/// One tick of a simple steam machine: the tank pays the recipe's
/// millibucket rate for its doubled duration, then the recipe's output comes
/// out of the recipe's input. All five share this tick, as
/// `registerSimpleSteamMachines` builds them from the one `SimpleSteamMachine`
/// class; the machine keys the recipe table, as GTM's machines each run their
/// own recipe type.
fn tick_steam_simple(scope: &mut mod_api::BlockEntityScope<'_>, machine: &str) {
    let Some((input, output, mut sm, pos, level, active)) = scope.with_view(|view| {
        (
            view.item_slot(SIMPLE_STEAM_INPUT as u32)
                .and_then(|slot| slot.to_owned()),
            view.item_slot(SIMPLE_STEAM_OUTPUT as u32)
                .and_then(|slot| slot.to_owned()),
            steam_simple_from(view.nbt()),
            view.position(),
            view.level(),
            read_active(view.nbt()),
        )
    }) else {
        return;
    };
    // A halted simple steam machine does nothing and shows idle, as GT's
    // `setActive(false)`; its venting cycle is not carried.
    if !active {
        switch_status(scope.host(), level, pos, false);
        return;
    }
    let result = {
        let host = scope.host();
        simple_steam_result(host, machine, input.as_ref(), output.as_ref())
    };
    let step = sm.tick(result.as_ref().map(|(_, recipe)| recipe));
    if step == MaceratorStep::Finished
        && let Some((key, recipe)) = result
    {
        finish_steam_simple(scope, input, output, key, recipe);
    }
    store_steam_simple(scope, &sm);
    switch_status(scope.host(), level, pos, sm.progress > 0);
}

/// Spend the recipe's inputs from the input slot and put its outputs in the
/// output, as `finish_steam_maceration` does for the macerator's slots.
fn finish_steam_simple(
    scope: &mut mod_api::BlockEntityScope<'_>,
    input: Option<ItemStack>,
    output: Option<ItemStack>,
    result: ItemKey,
    recipe: SimpleSteamRecipe,
) {
    let limit = {
        let host = scope.host();
        host.max_stack_size(result).unwrap_or(64)
    };
    let merged = match output {
        Some(mut stack) => {
            let count = stack.count().saturating_add(recipe.output_count).min(limit);
            let _ = stack.set_count(count);
            Some(stack)
        }
        None => ItemStack::new(result, recipe.output_count.min(limit)),
    };
    let next_input = input.and_then(|stack| {
        let left = stack.count().saturating_sub(recipe.input_count);
        ItemStack::new(stack.item(), left)
    });
    let _ = scope.with_view(|mut view| {
        let _ = view.set_item_slot(SIMPLE_STEAM_OUTPUT as u32, merged);
        // Unconditional, as the macerator's: a spent slot must clear, not
        // linger as a zero-count phantom.
        let _ = view.set_item_slot(SIMPLE_STEAM_INPUT as u32, next_input);
    });
}

/// Spend the recipe's three copper and one tin dust from whichever input
/// slot holds them, and put the four bronze dust in the output.
fn finish_mixing(
    scope: &mut mod_api::BlockEntityScope<'_>,
    slot_a: Option<ItemStack>,
    slot_b: Option<ItemStack>,
    output: Option<ItemStack>,
    result: ItemKey,
) {
    let limit = {
        let host = scope.host();
        host.max_stack_size(result).unwrap_or(64)
    };
    let merged = match output {
        Some(mut stack) => {
            let count = stack.count().saturating_add(MIXER_BRONZE_DUST).min(limit);
            let _ = stack.set_count(count);
            Some(stack)
        }
        None => ItemStack::new(result, MIXER_BRONZE_DUST.min(limit)),
    };
    // Spend from whichever slot holds the dust, GT's mixer matching its
    // inputs by content rather than slot; the host borrow ends here so the
    // slot writes below can take the scope mutably.
    let (next_a, next_b) = {
        let host = scope.host();
        let mut copper_left = MIXER_COPPER_DUST;
        let mut tin_left = MIXER_TIN_DUST;
        let mut spend = |stack: Option<ItemStack>| -> Option<ItemStack> {
            let stack = stack?;
            let id = item_id(host, stack.item());
            let take = match id.as_str() {
                COPPER_DUST_ITEM => copper_left.min(stack.count()),
                TIN_DUST_ITEM => tin_left.min(stack.count()),
                _ => 0,
            };
            if id == COPPER_DUST_ITEM {
                copper_left -= take;
            } else if id == TIN_DUST_ITEM {
                tin_left -= take;
            }
            let left = stack.count().saturating_sub(take);
            ItemStack::new(stack.item(), left)
        };
        (spend(slot_a), spend(slot_b))
    };
    let _ = scope.with_view(|mut view| {
        let _ = view.set_item_slot(MIXER_OUTPUT as u32, merged);
        // Unconditional, as the macerator's: a spent slot must clear, not
        // linger as a zero-count phantom.
        let _ = view.set_item_slot(MIXER_INPUT_A as u32, next_a);
        let _ = view.set_item_slot(MIXER_INPUT_B as u32, next_b);
    });
}

// ---------------------------------------------------------------------------
// The status property and the push queue
// ---------------------------------------------------------------------------

/// `recipe_logic_status`, GT's own "is it running" property, which switches the
/// model between the idle and the active overlay.
fn switch_status(host: &mut dyn ServerHost, level: LevelRef, pos: [i32; 3], working: bool) {
    let wanted = if working { "working" } else { "idle" };
    if level.block_property(host, pos, STATUS) == Some(wanted) {
        return;
    }
    let _ = level.set_block_property(
        host,
        pos,
        STATUS,
        wanted,
        BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS,
    );
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Push {
    Steam,
    Energy,
    Pipe,
}

static PUSH: Mutex<Vec<(String, [i32; 3], Push)>> = Mutex::new(Vec::new());

fn queue_push(level: LevelRef, pos: [i32; 3], push: Push) {
    let dimension = level.dimension_id().to_owned();
    let mut queue = PUSH.lock().unwrap_or_else(|poison| poison.into_inner());
    if !queue
        .iter()
        .any(|(dim, at, kind)| dim == &dimension && at == &pos && kind == &push)
    {
        queue.push((dimension, pos, push));
    }
}

/// The face a machine's `facing` names, for the boiler's front-face exclusion.
fn front_face(host: &dyn mod_api::Host, level: LevelRef, pos: [i32; 3]) -> Option<Direction> {
    match level.block_property(host, pos, FACING) {
        Some("north") => Some(Direction::North),
        Some("south") => Some(Direction::South),
        Some("east") => Some(Direction::East),
        Some("west") => Some(Direction::West),
        _ => None,
    }
}

/// `SteamBoilerMachine.autoOutput`: every side but the front and the down one.
fn push_steam(host: &mut dyn ServerHost, level: LevelRef, pos: [i32; 3]) {
    if block_at(host, level, pos).as_deref() != Some(BOILER) {
        return;
    }
    let front = front_face(host, level, pos);
    let Some(from) = entity_data(host, level, pos) else {
        return;
    };
    let mut from_tanks = read_tanks(&from, 2);
    let have = tank_amount(&from_tanks, BOILER_STEAM, STEAM);
    if have <= 0 {
        return;
    }
    for face in Direction::ALL {
        if face == Direction::Down || Some(face) == front {
            continue;
        }
        let normal = face.normal();
        let target = [pos[0] + normal[0], pos[1] + normal[1], pos[2] + normal[2]];
        let (cap, index, count) = match block_at(host, level, target).as_deref() {
            Some(TURBINE) => (TURBINE_STEAM_TANK_MB, TURBINE_STEAM, 2),
            Some(STEAM_MACERATOR) => (STEAM_MACERATOR_TANK_MB, STEAM_MACERATOR_STEAM, 1),
            Some(STEAM_ALLOY_SMELTER) => {
                (STEAM_ALLOY_SMELTER_TANK_MB, STEAM_ALLOY_SMELTER_STEAM, 1)
            }
            Some(STEAM_EXTRACTOR)
            | Some(STEAM_COMPRESSOR)
            | Some(STEAM_FORGE_HAMMER)
            | Some(STEAM_FURNACE)
            | Some(STEAM_ROCK_CRUSHER) => (SIMPLE_STEAM_TANK_MB, SIMPLE_STEAM_TANK, 1),
            // The pump's steam tank is the family's 16-bucket input; its water
            // cache is an output and takes nothing, so two tanks are read and
            // the water survives the rewrite.
            Some(PUMP) => (PUMP_TANK_MB, PUMP_STEAM, 2),
            // The pipes take the boiler's steam into their own tanks, and
            // pass it on from there.
            Some(PIPE_SMALL) => (PIPE_SMALL_CAPACITY, 0, 1),
            Some(PIPE_NORMAL) => (PIPE_NORMAL_CAPACITY, 0, 1),
            _ => continue,
        };
        let Some(to) = entity_data(host, level, target) else {
            continue;
        };
        let mut to_tanks = read_tanks(&to, count);
        let room = (cap - tank_amount(&to_tanks, index, STEAM)).max(0);
        let moved = have.min(room);
        if moved <= 0 {
            continue;
        }
        set_tank(&mut from_tanks, BOILER_STEAM, STEAM, have - moved);
        let now = tank_amount(&to_tanks, TURBINE_STEAM, STEAM) + moved;
        set_tank(&mut to_tanks, TURBINE_STEAM, STEAM, now);
        let mut from_data = from.clone();
        write_tanks(&mut from_data, &from_tanks);
        let mut to_data = to.clone();
        write_tanks(&mut to_data, &to_tanks);
        merge_data(host, level, pos, from_data);
        merge_data(host, level, target, to_data);
        return;
    }
}

/// `NotifiableEnergyContainer`'s push: one amp of LV into each neighbour.
fn push_energy(host: &mut dyn ServerHost, level: LevelRef, pos: [i32; 3]) {
    if block_at(host, level, pos).as_deref() != Some(TURBINE) {
        return;
    }
    let Some(from) = entity_data(host, level, pos) else {
        return;
    };
    let have = read_int(&from, KEY_ENERGY);
    if have <= 0 {
        return;
    }
    for face in Direction::ALL {
        let normal = face.normal();
        let target = [pos[0] + normal[0], pos[1] + normal[1], pos[2] + normal[2]];
        // The turbine feeds whichever energy-taking machine it touches: the
        // macerator and the mixer alike.
        let capacity = match block_at(host, level, target).as_deref() {
            Some(MACERATOR) => MACERATOR_CAPACITY,
            Some(MIXER) => MIXER_CAPACITY,
            _ => continue,
        };
        let Some(to) = entity_data(host, level, target) else {
            continue;
        };
        let room = (capacity - read_int(&to, KEY_ENERGY)).max(0);
        let moved = have.min(TURBINE_MAX_TRANSFER).min(room);
        if moved <= 0 {
            continue;
        }
        let mut from_data = from.clone();
        write_int(&mut from_data, KEY_ENERGY, have - moved);
        let mut to_data = to.clone();
        write_int(&mut to_data, KEY_ENERGY, read_int(&to, KEY_ENERGY) + moved);
        merge_data(host, level, pos, from_data);
        merge_data(host, level, target, to_data);
        return;
    }
}

/// The pipe's export, `FluidPipeBlockEntity.update`: the tick counter moves
/// every tick, and on GT's five-tick cycle the pipe gives out at most half
/// its capacity — split by each candidate's room, the face it last received
/// from skipped. The candidates are the adjacent pipes (their own tanks, of
/// the same fluid or none), the machines whose input is steam, and — for
/// water only — the boiler's water tank, GT's one input: its steam tank is
/// an output, so a pipe never feeds steam back into one.
fn push_pipe(host: &mut dyn ServerHost, level: LevelRef, pos: [i32; 3]) {
    let capacity = match block_at(host, level, pos).as_deref() {
        Some(PIPE_SMALL) => PIPE_SMALL_CAPACITY,
        Some(PIPE_NORMAL) => PIPE_NORMAL_CAPACITY,
        _ => return,
    };
    let Some(data) = entity_data(host, level, pos) else {
        return;
    };
    let ticks = read_int(&data, KEY_PIPE_TICKS) + 1;
    let mut from_data = data.clone();
    write_int(&mut from_data, KEY_PIPE_TICKS, ticks);
    // GT's export cycle: `FluidPipeBlockEntity.update` distributes only on
    // `getOffsetTimer() % FREQUENCY == 0`. The port's pipe carries no per-pipe
    // random phase (GTM's `offset = RNG.nextInt(20)`), so the counter starts at
    // 0 and the pass runs every fifth tick; off-cycle the pipe only ages.
    if ticks % PIPE_FREQUENCY != 0 {
        merge_data(host, level, pos, from_data);
        return;
    }
    let tanks = read_tanks(&data, 1);
    let held = tanks
        .first()
        .and_then(|tank| tank.0.as_ref().map(|fluid| (fluid.as_str(), tank.1)));
    let Some((fluid, amount)) = held.filter(|(_, amount)| *amount > 0) else {
        merge_data(host, level, pos, from_data);
        return;
    };
    // The room each candidate has, as GTM's simulate-fills do: a pipe's tank
    // (the same fluid or none) or a machine's steam tank.
    let received = read_pipe_received(&data);
    let mut rooms: Vec<(usize, i32)> = Vec::new();
    for (face_index, face) in Direction::ALL.iter().enumerate() {
        if face_index as i32 == received {
            continue;
        }
        let normal = face.normal();
        let target = [pos[0] + normal[0], pos[1] + normal[1], pos[2] + normal[2]];
        let id = block_at(host, level, target);
        let room = match id.as_deref() {
            Some(PIPE_SMALL) | Some(PIPE_NORMAL) => {
                let pipe_capacity = if id.as_deref() == Some(PIPE_SMALL) {
                    PIPE_SMALL_CAPACITY
                } else {
                    PIPE_NORMAL_CAPACITY
                };
                let Some(to) = entity_data(host, level, target) else {
                    continue;
                };
                let their = read_tanks(&to, 1);
                match their.first() {
                    Some((Some(their_fluid), used)) if their_fluid == fluid => {
                        (pipe_capacity - used).max(0)
                    }
                    Some((None, _)) => pipe_capacity,
                    _ => continue,
                }
            }
            Some(TURBINE)
            | Some(STEAM_MACERATOR)
            | Some(STEAM_ALLOY_SMELTER)
            | Some(STEAM_EXTRACTOR)
            | Some(STEAM_COMPRESSOR)
            | Some(STEAM_FORGE_HAMMER)
            | Some(STEAM_FURNACE)
            | Some(STEAM_ROCK_CRUSHER) => {
                // The machines' tanks take steam; what the pipe holds is
                // steam in this slice, and anything else finds no taker.
                if fluid != STEAM {
                    continue;
                }
                let Some(to) = entity_data(host, level, target) else {
                    continue;
                };
                let their = read_tanks(&to, 1);
                (TURBINE_STEAM_TANK_MB - tank_amount(&their, 0, STEAM)).max(0)
            }
            Some(PUMP) => {
                // The pump's steam tank is the family's 16-bucket input; its
                // water tank is the cache it gives out, and takes nothing from
                // a pipe. Only steam flows in.
                if fluid != STEAM {
                    continue;
                }
                let Some(to) = entity_data(host, level, target) else {
                    continue;
                };
                let their = read_tanks(&to, 2);
                (PUMP_TANK_MB - tank_amount(&their, PUMP_STEAM, STEAM)).max(0)
            }
            Some(BOILER) => {
                // GT's water tank is the boiler's one input (`IO.IN`, filtered
                // to water); its steam tank is an output. Only water flows in:
                // a pipe holding steam finds no taker here, as GT's does not.
                if fluid != WATER {
                    continue;
                }
                let Some(to) = entity_data(host, level, target) else {
                    continue;
                };
                let their = read_tanks(&to, 2);
                (WATER_TANK_MB - tank_amount(&their, BOILER_WATER, WATER)).max(0)
            }
            _ => continue,
        };
        if room > 0 {
            rooms.push((face_index, room));
        }
    }
    let received_face = (received >= 0).then_some(received as usize);
    let transactions = pipe_distribution(amount, capacity, received_face, &rooms);
    if transactions.is_empty() {
        merge_data(host, level, pos, from_data);
        return;
    }
    // Execute the pass: each send lands in its target's tank, and a pipe
    // target records the face it received from — the face its own next pass
    // skips, so a line of pipes does not slosh its contents back.
    let mut sent = 0;
    for (face_index, send) in &transactions {
        let face = Direction::ALL[*face_index];
        let normal = face.normal();
        let target = [pos[0] + normal[0], pos[1] + normal[1], pos[2] + normal[2]];
        let Some(mut to) = entity_data(host, level, target) else {
            continue;
        };
        match block_at(host, level, target).as_deref() {
            Some(PIPE_SMALL) | Some(PIPE_NORMAL) => {
                let mut to_tanks = read_tanks(&to, 1);
                let now = tank_amount(&to_tanks, 0, fluid) + send;
                set_tank(&mut to_tanks, 0, fluid, now);
                write_tanks(&mut to, &to_tanks);
                let back = face.opposite();
                let index = Direction::ALL
                    .iter()
                    .position(|other| *other == back)
                    .map_or(-1, |index| index as i32);
                write_int(&mut to, KEY_PIPE_RECEIVED, index);
            }
            // The boiler's water tank, GT's one input: water only, and the
            // whole two-tank list rewritten so the steam tank survives.
            Some(BOILER) => {
                let mut to_tanks = read_tanks(&to, 2);
                let now = tank_amount(&to_tanks, BOILER_WATER, WATER) + send;
                set_tank(&mut to_tanks, BOILER_WATER, WATER, now);
                write_tanks(&mut to, &to_tanks);
            }
            // The pump's steam tank: the send is steam by construction, and the
            // whole two-tank list rewritten so the water cache survives.
            Some(PUMP) => {
                let mut to_tanks = read_tanks(&to, 2);
                let now = tank_amount(&to_tanks, PUMP_STEAM, STEAM) + send;
                set_tank(&mut to_tanks, PUMP_STEAM, STEAM, now);
                write_tanks(&mut to, &to_tanks);
            }
            // A machine's steam tank: the send is steam by construction.
            _ => {
                let mut to_tanks = read_tanks(&to, 1);
                let now = tank_amount(&to_tanks, 0, STEAM) + send;
                set_tank(&mut to_tanks, 0, STEAM, now);
                write_tanks(&mut to, &to_tanks);
            }
        }
        merge_data(host, level, target, to);
        sent += send;
    }
    // The pipe gives out what went, and forgets the face it received from:
    // the next pass may send there again, as GTM's cycle does.
    let mut from_tanks = read_tanks(&from_data, 1);
    set_tank(&mut from_tanks, 0, fluid, amount - sent);
    write_tanks(&mut from_data, &from_tanks);
    write_int(&mut from_data, KEY_PIPE_RECEIVED, -1);
    merge_data(host, level, pos, from_data);
}

// ---------------------------------------------------------------------------
// Clicks: inserting fuel or ore
// ---------------------------------------------------------------------------

/// Put up to a stack of `held` into `slot`, taking what went in from the
/// player's hand (none in creative); what went in.
fn insert(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
    slot: usize,
    player: PlayerRef,
    hand: Hand,
    held: &ItemStack,
) -> u32 {
    let resource = ItemResource::of(held);
    let target = ItemPlace::BlockEntity {
        level,
        pos,
        side: None,
        slot,
    };
    let source = ItemPlace::PlayerHand {
        player: player.uuid(),
        hand,
    };
    let creative = player.is_creative(host).unwrap_or(false);
    host.transaction(|host, tx| {
        let moved = target
            .insert(host, tx, &resource, held.count())
            .unwrap_or(0);
        if moved > 0 && !creative {
            let _ = source.extract(host, tx, &resource, moved);
        }
        Ok::<u32, ()>(moved)
    })
    .unwrap_or(0)
}

// ---------------------------------------------------------------------------
// `/gtceu`
// ---------------------------------------------------------------------------

/// The one-line state the e2e parses, per machine. `tag` is echoed so a script
/// can tell this reply from an earlier one for the same block.
fn status_text(host: &mut dyn ServerHost, level: LevelRef, pos: [i32; 3], tag: &str) -> String {
    let tag = if tag.is_empty() {
        String::new()
    } else {
        format!(" tag={tag}")
    };
    let at = format!("{tag} x={} y={} z={}", pos[0], pos[1], pos[2]);
    let Some(name) = block_at(host, level, pos) else {
        return format!("gtceu nothing{at}");
    };
    let Some(entity) = host.block_entity(level, pos) else {
        return format!("gtceu nothing{at}");
    };
    let Some(data) = entity.data(host) else {
        return format!("gtceu nothing{at}");
    };
    match name.as_str() {
        BOILER => {
            let boiler = boiler_from(&data);
            format!(
                "gtceu boiler {at} burn={}/{} temp={}/{} water={}/{} steam={}/{} dry={}",
                boiler.burn,
                boiler.burn_total,
                boiler.temperature,
                MAX_TEMPERATURE,
                boiler.water_mb,
                WATER_TANK_MB,
                boiler.steam_mb,
                STEAM_TANK_MB,
                i32::from(boiler.dry),
            )
        }
        TURBINE => {
            let turbine = turbine_from(&data);
            format!(
                "gtceu turbine {at} steam={}/{} energy={}/{} progress={}/{} water={}/{}",
                turbine.steam_mb,
                TURBINE_STEAM_TANK_MB,
                turbine.energy,
                TURBINE_CAPACITY,
                turbine.progress,
                TURBINE_DURATION,
                turbine.water_mb,
                TURBINE_OUTPUT_TANK_MB,
            )
        }
        PIPE_SMALL | PIPE_NORMAL => {
            let capacity = if name == PIPE_SMALL {
                PIPE_SMALL_CAPACITY
            } else {
                PIPE_NORMAL_CAPACITY
            };
            let tanks = read_tanks(&data, 1);
            let fluid = tanks
                .first()
                .and_then(|tank| tank.0.as_deref())
                .unwrap_or("none");
            let amount = tanks.first().map_or(0, |tank| tank.1);
            format!(
                "gtceu {} pipe {at} fluid={} amount={}/{} received={}",
                if name == PIPE_SMALL {
                    "small"
                } else {
                    "normal"
                },
                fluid,
                amount,
                capacity,
                read_pipe_received(&data),
            )
        }
        MACERATOR => {
            let macerator = macerator_from(&data);
            let input = slot_text(host, &entity, MACERATOR_INPUT);
            let output = slot_text(host, &entity, MACERATOR_OUTPUT);
            format!(
                "gtceu macerator {at} energy={}/{} progress={}/{} eu/t={} input={} output={}",
                macerator.energy,
                MACERATOR_CAPACITY,
                macerator.progress,
                MACERATOR_DURATION,
                MACERATOR_EUT,
                input,
                output,
            )
        }
        MIXER => {
            let mixer = mixer_from(&data);
            let input_a = slot_text(host, &entity, MIXER_INPUT_A);
            let input_b = slot_text(host, &entity, MIXER_INPUT_B);
            let output = slot_text(host, &entity, MIXER_OUTPUT);
            format!(
                "gtceu mixer {at} energy={}/{} progress={}/{} eu/t={} inputs {} | {} output {}",
                mixer.energy,
                MIXER_CAPACITY,
                mixer.progress,
                MIXER_DURATION,
                MIXER_EUT,
                input_a,
                input_b,
                output,
            )
        }
        STEAM_MACERATOR => {
            let sm = steam_macerator_from(&data);
            let input = slot_text(host, &entity, STEAM_MACERATOR_INPUT);
            let output = slot_text(host, &entity, STEAM_MACERATOR_OUTPUT);
            format!(
                "gtceu steam macerator {at} steam={}/{} progress={}/{} mb/t={} input={} output={}",
                sm.steam_mb,
                STEAM_MACERATOR_TANK_MB,
                sm.progress,
                STEAM_MACERATOR_DURATION,
                MACERATOR_EUT * STEAM_MACERATOR_CONVERSION,
                input,
                output,
            )
        }
        STEAM_ALLOY_SMELTER => {
            let sm = steam_alloy_smelter_from(&data);
            let input_a = slot_text(host, &entity, STEAM_ALLOY_SMELTER_INPUT_A);
            let input_b = slot_text(host, &entity, STEAM_ALLOY_SMELTER_INPUT_B);
            let output = slot_text(host, &entity, STEAM_ALLOY_SMELTER_OUTPUT);
            format!(
                "gtceu steam alloy smelter {at} steam={}/{} progress={}/{} mb/t={} input_a={} input_b={} output={}",
                sm.steam_mb,
                STEAM_ALLOY_SMELTER_TANK_MB,
                sm.progress,
                STEAM_ALLOY_SMELTER_DURATION,
                ALLOY_SMELTER_EUT,
                input_a,
                input_b,
                output,
            )
        }
        PUMP => {
            let tanks = read_tanks(&data, 2);
            let ticks = read_int(&data, KEY_PUMP_TICKS).max(0);
            format!(
                "gtceu pump {at} water={}/{} steam={}/{} cycle={}/{} pumped={}",
                tank_amount(&tanks, PUMP_WATER, WATER),
                PUMP_TANK_MB,
                tank_amount(&tanks, PUMP_STEAM, STEAM),
                PUMP_TANK_MB,
                ticks % PUMP_CYCLE_TICKS as i32,
                PUMP_CYCLE_TICKS,
                ticks / PUMP_CYCLE_TICKS as i32,
            )
        }
        STEAM_EXTRACTOR | STEAM_COMPRESSOR | STEAM_FORGE_HAMMER | STEAM_FURNACE
        | STEAM_ROCK_CRUSHER => {
            let sm = steam_simple_from(&data);
            let input = slot_text(host, &entity, SIMPLE_STEAM_INPUT);
            let output = slot_text(host, &entity, SIMPLE_STEAM_OUTPUT);
            let display = match name.as_str() {
                STEAM_EXTRACTOR => "extractor",
                STEAM_COMPRESSOR => "compressor",
                STEAM_FORGE_HAMMER => "forge hammer",
                STEAM_FURNACE => "furnace",
                _ => "rock crusher",
            };
            // The running recipe's numbers, when the input has one — the
            // furnace's and the rock crusher's tables are empty, so theirs
            // show none.
            let recipe = entity
                .item_slot(host, SIMPLE_STEAM_INPUT as u32)
                .ok()
                .flatten()
                .and_then(|stack| simple_steam_recipe(&name, &item_id(host, stack.item())));
            let duration = recipe
                .map(|recipe| recipe.duration.to_string())
                .unwrap_or_else(|| "-".to_owned());
            let mb_per_tick = recipe.map_or(0, |recipe| recipe.mb_per_tick);
            format!(
                "gtceu steam {display} {at} steam={}/{} progress={}/{} mb/t={} input={} output={}",
                sm.steam_mb,
                SIMPLE_STEAM_TANK_MB,
                sm.progress,
                duration,
                mb_per_tick,
                input,
                output,
            )
        }
        _ => format!("gtceu nothing{at}"),
    }
}

fn slot_text(host: &mut dyn ServerHost, entity: &mod_api::BlockEntityRef, slot: usize) -> String {
    match entity.item_slot(host, slot as u32) {
        Ok(Some(stack)) => format!("{}:{}", item_id(host, stack.item()), stack.count()),
        _ => "none".to_owned(),
    }
}

/// A machine's output slot into the player's inventory (`/gtceu take`).
fn take_output(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
    player: Option<PlayerRef>,
) -> String {
    let nothing = format!("gtceu nothing x={} y={} z={}", pos[0], pos[1], pos[2]);
    // The macerator's and the mixer's output slot are the only ones this
    // slice lets `/gtceu take` pull from.
    let output_slot = match block_at(host, level, pos).as_deref() {
        Some(MACERATOR) => MACERATOR_OUTPUT,
        Some(MIXER) => MIXER_OUTPUT,
        Some(STEAM_MACERATOR) => STEAM_MACERATOR_OUTPUT,
        Some(STEAM_ALLOY_SMELTER) => STEAM_ALLOY_SMELTER_OUTPUT,
        Some(STEAM_EXTRACTOR)
        | Some(STEAM_COMPRESSOR)
        | Some(STEAM_FORGE_HAMMER)
        | Some(STEAM_FURNACE)
        | Some(STEAM_ROCK_CRUSHER) => SIMPLE_STEAM_OUTPUT,
        _ => return nothing,
    };
    let Some(handler) = level.capability(host, &mod_api::ITEMS, pos, None) else {
        return "gtceu took none".to_owned();
    };
    let Some(resource) = handler.resource(host, output_slot) else {
        return "gtceu took none".to_owned();
    };
    let amount = handler.amount(host, output_slot);
    let moved = host
        .transaction(|host, tx| {
            Ok::<u32, ()>(
                handler
                    .extract_at(host, tx, output_slot, &resource, amount)
                    .unwrap_or(0),
            )
        })
        .unwrap_or(0);
    if moved == 0 {
        return "gtceu took none".to_owned();
    }
    let id = item_id(host, resource.item());
    if let Some(player) = player
        && let Some(stack) = resource.to_stack(moved)
    {
        let _ = player.give_stack(host, stack);
    }
    format!("gtceu took {id} x{moved}")
}

/// Fill the boiler's water tank from a held water bucket: up to a bucket's
/// 1000 mB, as much as the tank's room takes. The bucket comes back empty in
/// the player's hand (a creative player keeps it, as `insert` keeps creative
/// stacks). What went in, in mB; 0 when the tank is already full.
fn fill_boiler_water(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
    player: PlayerRef,
    hand: Hand,
) -> u32 {
    let Some(mut data) = entity_data(host, level, pos) else {
        return 0;
    };
    let mut tanks = read_tanks(&data, 2);
    let room = (WATER_TANK_MB - tank_amount(&tanks, BOILER_WATER, WATER)).max(0);
    let moved = 1000.min(room) as u32;
    if moved == 0 {
        return 0;
    }
    let now = tank_amount(&tanks, BOILER_WATER, WATER) + moved as i32;
    set_tank(&mut tanks, BOILER_WATER, WATER, now);
    write_tanks(&mut data, &tanks);
    merge_data(host, level, pos, data);
    if !player.is_creative(host).unwrap_or(false) {
        give_empty_bucket(host, player, hand);
    }
    moved
}

/// The empty bucket a filled one leaves behind, swapped in one transaction so
/// the tank and the hand cannot disagree; creative keeps both.
fn give_empty_bucket(host: &mut dyn ServerHost, player: PlayerRef, hand: Hand) {
    let empty_key = Identifier::parse_namespaced(BUCKET_ITEM).and_then(|id| host.item_key(&id));
    if let Some(empty_key) = empty_key
        && let Some(empty) = ItemStack::new(empty_key, 1)
    {
        let target = ItemPlace::PlayerHand {
            player: player.uuid(),
            hand,
        };
        let resource = ItemResource::of(&empty);
        let _ = host.transaction(|host, tx| {
            let _ = target.exchange(host, tx, &resource, 1);
            Ok::<(), ()>(())
        });
    }
}

/// Fill a machine's input tank from outside (`/gtceu fill`): the pipe a player
/// would put there, not a bucket GT would accept (the solid boiler takes no
/// container, only a fluid handler against it).
fn fill_tank(host: &mut dyn ServerHost, level: LevelRef, pos: [i32; 3], amount: i32) -> String {
    let nothing = format!("gtceu nothing x={} y={} z={}", pos[0], pos[1], pos[2]);
    let Some(name) = block_at(host, level, pos) else {
        return nothing;
    };
    let (fluid, index, capacity, count) = match name.as_str() {
        BOILER => (WATER, BOILER_WATER, WATER_TANK_MB, 2),
        TURBINE => (STEAM, TURBINE_STEAM, TURBINE_STEAM_TANK_MB, 2),
        STEAM_MACERATOR => (STEAM, STEAM_MACERATOR_STEAM, STEAM_MACERATOR_TANK_MB, 1),
        STEAM_ALLOY_SMELTER => (
            STEAM,
            STEAM_ALLOY_SMELTER_STEAM,
            STEAM_ALLOY_SMELTER_TANK_MB,
            1,
        ),
        STEAM_EXTRACTOR | STEAM_COMPRESSOR | STEAM_FORGE_HAMMER | STEAM_FURNACE
        | STEAM_ROCK_CRUSHER => (STEAM, SIMPLE_STEAM_TANK, SIMPLE_STEAM_TANK_MB, 1),
        // The pump's input is steam; its water tank is the cache it pulls and
        // gives out, and survives the rewrite.
        PUMP => (STEAM, PUMP_STEAM, PUMP_TANK_MB, 2),
        _ => return nothing,
    };
    let Some(mut data) = entity_data(host, level, pos) else {
        return nothing;
    };
    let mut tanks = read_tanks(&data, count);
    let room = (capacity - tank_amount(&tanks, index, fluid)).max(0);
    let moved = amount.max(0).min(room);
    if moved > 0 {
        let now = tank_amount(&tanks, index, fluid) + moved;
        set_tank(&mut tanks, index, fluid, now);
        write_tanks(&mut data, &tanks);
        merge_data(host, level, pos, data);
    }
    format!("gtceu filled {fluid} x{moved}")
}
