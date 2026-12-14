//! The machine screens — one menu type per container slot count, one factory
//! for the three, and a GT-style layout per machine drawn over the engine's
//! default panel and slot frames.
//!
//! The menu types are content declarations (`data/gtceu/sunrise/menu/`) of as
//! many container slots and live data slots as the machines carry:
//! `machine_0` for the pump's zero-slot screen, `machine_1` for the boiler's
//! one fuel slot, `machine_2` for the one-input one-output machines,
//! `machine_3` for the mixer's and the alloy smelter's two-input machines. The
//! machine's tick fills the data slots — `[progress, duration, tank-or-buffer]`,
//! the boiler's `[water, steam, temperature]`, or the pump's
//! `[water, steam, cycle]` — and the screen reads them each frame.
//!
//! The coordinates are the port's own, GT-shaped on a vanilla 176×166 panel:
//! the boiler's three gauges sit at GT's `SteamBoilerMachine.createUI`
//! positions (steam x=70, water x=83, temperature x=96, each 10×54 at y=26,
//! filled down-to-up), the workable machines put their input left, output
//! right, a progress bar between and the tank gauge on the right. GT's own
//! GUI textures (`gui/...` widgets) are not carried — the gauges and the bar
//! are plain fills (a gap, stated as one).

use mod_api::{
    ClientHost, DrawContext, MenuScreen, MenuScreenFactory, MenuScreenFrame, MenuScreenLayout,
    MenuScreenOpen, ScreenSlot,
};

use crate::{
    BOILER, MACERATOR, MIXER, PUMP, STEAM_ALLOY_SMELTER, STEAM_COMPRESSOR, STEAM_EXTRACTOR,
    STEAM_FORGE_HAMMER, STEAM_FURNACE, STEAM_MACERATOR, STEAM_ROCK_CRUSHER,
};

/// What a machine's third data slot shows, and how full it reads.
#[derive(Clone, Copy)]
enum Gauge {
    /// A steam machine's input tank: millibuckets of the 16,000-mB tank.
    SteamTank,
    /// The LV macerator's buffer: EU of its 2,048-EU buffer.
    Eu,
    /// The boiler: water (slot 0), steam (slot 1) and temperature (slot 2),
    /// each 0..=16,000 mB or 0..=500 °C.
    Boiler,
    /// The pump: water (slot 0) and steam (slot 1), each 0..=16,000 mB, and
    /// its eighty-tick cycle (slot 2), 0..=80.
    Pump,
}

/// One machine's screen: its slot geometry, its gauge and its progress bar.
#[derive(Clone)]
struct MachineUi {
    gauge: Gauge,
    slots: Vec<Option<ScreenSlot>>,
    /// The progress bar's box `[x, y, w, h]`, for the workable machines; the
    /// boiler's temperature gauge is its progress.
    arrow: Option<[f32; 4]>,
}

const STEAM_COLOR: u32 = 0xFFD8_D8D8;
const WATER_COLOR: u32 = 0xFF3F_76E4;
const EU_COLOR: u32 = 0xFF7F_CF3F;
const BAR_BACK: u32 = 0xFF37_3737;
const BAR_FILL: u32 = 0xFFE0_E0E0;
const GAUGE_BACK: u32 = 0xFF1E_1E1E;
const TEMP_COOL: u32 = 0xFF9A_9A9A;
const TEMP_HOT: u32 = 0xFFE8_4B16;

/// The machine a block is, or None for a block with no machine screen. The
/// five simple steam machines and the steam macerator share `machine_2`; the
/// mixer and the alloy smelter `machine_3`.
fn machine_ui(block: &str) -> Option<MachineUi> {
    let slot = |x: f32, y: f32| {
        Some(ScreenSlot {
            position: [x, y],
            no_item_icon: None,
        })
    };
    match block {
        BOILER => Some(MachineUi {
            gauge: Gauge::Boiler,
            // The fuel slot where GT's boiler screen carries its canister
            // overlay (43, 44); the gauges below are GT's own coordinates.
            slots: vec![slot(43.0, 44.0)],
            arrow: None,
        }),
        MACERATOR => Some(workable(Gauge::Eu, 2)),
        STEAM_MACERATOR | STEAM_EXTRACTOR | STEAM_COMPRESSOR | STEAM_FORGE_HAMMER
        | STEAM_FURNACE | STEAM_ROCK_CRUSHER => Some(workable(Gauge::SteamTank, 2)),
        MIXER => Some(workable(Gauge::Eu, 3)),
        STEAM_ALLOY_SMELTER => Some(workable(Gauge::SteamTank, 3)),
        // The pump holds no items, so its screen is its gauges alone — the
        // boiler's three-column layout, the third reading its cycle.
        PUMP => Some(MachineUi {
            gauge: Gauge::Pump,
            slots: vec![],
            arrow: None,
        }),
        _ => None,
    }
}

/// A workable machine's screen: `two` puts one input and one output with the
/// bar between, `three` stacks the two inputs and centres the output.
fn workable(gauge: Gauge, two: usize) -> MachineUi {
    let slot = |x: f32, y: f32| {
        Some(ScreenSlot {
            position: [x, y],
            no_item_icon: None,
        })
    };
    let (slots, arrow) = match two {
        2 => (
            vec![slot(35.0, 17.0), slot(119.0, 17.0)],
            [61.0, 22.0, 52.0, 10.0],
        ),
        _ => (
            vec![slot(35.0, 17.0), slot(35.0, 39.0), slot(119.0, 28.0)],
            [61.0, 33.0, 52.0, 10.0],
        ),
    };
    MachineUi {
        gauge,
        slots,
        arrow: Some(arrow),
    }
}

impl MachineUi {
    /// One frame of the screen. The draw context counts scaled GUI pixels from
    /// the screen's top left; `frame.origin` is the panel's top left in the
    /// same units, so every panel-relative box shifts by it.
    fn draw(&self, _host: &dyn ClientHost, frame: MenuScreenFrame<'_>, ctx: &mut dyn DrawContext) {
        let data = frame.data;
        let o = frame.origin;
        let at = |x: f32, y: f32, w: f32, h: f32| [o[0] + x, o[1] + y, w, h];
        match self.gauge {
            Gauge::SteamTank => {
                let mb = data.get(2).copied().unwrap_or(0).max(0) as f32;
                self.tank(ctx, at(152.0, 17.0, 16.0, 54.0), STEAM_COLOR, mb / 16_000.0);
            }
            Gauge::Eu => {
                let eu = data.get(2).copied().unwrap_or(0).max(0) as f32;
                self.tank(ctx, at(152.0, 17.0, 16.0, 54.0), EU_COLOR, eu / 2_048.0);
            }
            Gauge::Boiler => {
                let water = data.first().copied().unwrap_or(0).max(0) as f32;
                let steam = data.get(1).copied().unwrap_or(0).max(0) as f32;
                let temp = data.get(2).copied().unwrap_or(0).max(0) as f32;
                self.tank(
                    ctx,
                    at(70.0, 26.0, 10.0, 54.0),
                    STEAM_COLOR,
                    steam / 16_000.0,
                );
                self.tank(
                    ctx,
                    at(83.0, 26.0, 10.0, 54.0),
                    WATER_COLOR,
                    water / 16_000.0,
                );
                // The temperature column: grey at the bottom of the fill to
                // orange-red at its top, as GT's heat bar reads.
                let h = 54.0 * (temp / 500.0).clamp(0.0, 1.0);
                ctx.fill(at(96.0, 26.0, 10.0, 54.0), GAUGE_BACK);
                if h > 1.0 {
                    ctx.fill_gradient(at(97.0, 27.0 + 53.0 - h, 8.0, h - 1.0), TEMP_HOT, TEMP_COOL);
                }
                self.border(ctx, at(96.0, 26.0, 10.0, 54.0));
            }
            Gauge::Pump => {
                let water = data.first().copied().unwrap_or(0).max(0) as f32;
                let steam = data.get(1).copied().unwrap_or(0).max(0) as f32;
                let cycle = data.get(2).copied().unwrap_or(0).max(0) as f32;
                self.tank(
                    ctx,
                    at(70.0, 26.0, 10.0, 54.0),
                    STEAM_COLOR,
                    steam / 16_000.0,
                );
                self.tank(
                    ctx,
                    at(83.0, 26.0, 10.0, 54.0),
                    WATER_COLOR,
                    water / 16_000.0,
                );
                // The cycle column: the pump's eighty-tick cycle, filling as
                // the boiler's temperature does.
                let frac = (cycle / 80.0).clamp(0.0, 1.0);
                self.tank(ctx, at(96.0, 26.0, 10.0, 54.0), BAR_FILL, frac);
            }
        }
        if let Some(bar) = self.arrow {
            let progress = data.first().copied().unwrap_or(0).max(0) as f32;
            let duration = data.get(1).copied().unwrap_or(0).max(0) as f32;
            ctx.fill(at(bar[0], bar[1], bar[2], bar[3]), BAR_BACK);
            if duration > 0.0 {
                let frac = (progress / duration).clamp(0.0, 1.0);
                if frac > 0.0 {
                    ctx.fill(at(bar[0], bar[1], bar[2] * frac, bar[3]), BAR_FILL);
                }
            }
        }
    }

    /// A gauge: the dark well, the fluid's column filling down-to-up, and the
    /// one-pixel black border last. The box is already in draw coordinates.
    fn tank(&self, ctx: &mut dyn DrawContext, box_: [f32; 4], color: u32, frac: f32) {
        ctx.fill(box_, GAUGE_BACK);
        let h = box_[3] * frac.clamp(0.0, 1.0);
        if h > 1.0 {
            ctx.fill(
                [box_[0] + 1.0, box_[1] + box_[3] - h, box_[2] - 2.0, h - 1.0],
                color,
            );
        }
        self.border(ctx, box_);
    }

    fn border(&self, ctx: &mut dyn DrawContext, box_: [f32; 4]) {
        let [x, y, w, h] = box_;
        ctx.fill([x, y, w, 1.0], 0xFF00_0000);
        ctx.fill([x, y + h - 1.0, w, 1.0], 0xFF00_0000);
        ctx.fill([x, y, 1.0, h], 0xFF00_0000);
        ctx.fill([x + w - 1.0, y, 1.0, h], 0xFF00_0000);
    }
}

/// The factory: builds the opening's screen from the block its container
/// opened, declining a block with no machine screen.
struct MachineScreenFactory;

impl MenuScreenFactory for MachineScreenFactory {
    fn create(&self, _host: &dyn ClientHost, open: MenuScreenOpen<'_>) -> Option<MenuScreen> {
        let ui = machine_ui(open.block?)?;
        let layout = MenuScreenLayout {
            width: 176.0,
            height: 166.0,
            slots: ui.slots.clone(),
            inventory_y: 84.0,
            inventory_x: 8.0,
            ..Default::default()
        };
        Some(MenuScreen::new(layout).with_draw(move |host, frame, ctx| ui.draw(host, frame, ctx)))
    }
}

/// Register the machine menu types' screens, as `MenuScreens.SCREENS` does for
/// the vanilla menus. `machine_0` is the pump's zero-slot screen.
pub fn register(r: &mut dyn mod_api::Registrar) {
    for menu in [
        "gtceu:machine_0",
        "gtceu:machine_1",
        "gtceu:machine_2",
        "gtceu:machine_3",
    ] {
        let _ = r.register_menu_screen(menu, std::sync::Arc::new(MachineScreenFactory));
    }
}
