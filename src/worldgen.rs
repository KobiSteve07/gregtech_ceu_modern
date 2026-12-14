//! GTM 7.0.2's vein-based ore generation, as the engine's native feature type.
//!
//! Upstream, veins are a datapack-driven registry (`data/gtceu/gtceu/
//! ore_vein/*.json`, decoded by `OreVeinDefinition.DIRECT_CODEC`) placed by
//! `OrePlacer` from a `ChunkGeneratorMixin` hook into `applyBiomeDecoration`:
//! every 3x3-chunk grid cell (`OreVeinUtil.getVeinCenter`, config
//! `worldgen.oreVeins.oreVeinGridSize`/`oreVeinRandomOffset`, defaults 3 and
//! 12) picks one vein per applicable layer by weight among the registered
//! veins of its biome, samples the centre's Y from the vein's `height_range`,
//! and `VeinedVeinGenerator.generate` carves the cluster: a cube of
//! `ceil(size/2)` around the centre, perforated by two vanilla-noise density
//! functions (`GTDensityFunctions`: the toggle `vein_toggle` = interpolated
//! `Noises.ORE_VEININESS` at 1.5/1.5, the ridged `vein_ridged` = -0.08 +
//! max(|`ORE_VEIN_A`|, |`ORE_VEIN_B`)| at 4/4), gated by
//! `veininess_threshold`, the layer's substrate rule (`WorldGenLayers`: the
//! vein only replaces its own layer's stone family) and a per-position
//! richness chance, then weighted-picks its ore (`GTUtil.getRandomItem`).
//! Writes are deferred behind a per-position `Xoroshiro(randomSeed)` so any
//! chunk recomputes any position identically ("fully deterministic regardless
//! of chunk order" - `VeinedVeinGenerator:198`).
//!
//! This module transcribes that algorithm for the slice's two overworld
//! veins - `copper` (deepslate layer, weight 80 of the deepslate pool's 340)
//! and `cassiterite` (stone layer, weight 80 of the stone pool's 860) - the
//! two whose every ore the port carries, on the engine's surfaces:
//!
//! - **Placement.** The engine hands each chunk one feature invocation at a
//!   chunk-corner origin. GTM's grid cells are re-derived canonically from
//!   the world seed (`ctx.seed()`) instead of a per-chunk random, so every
//!   chunk overlapping a vein computes the same centre, size, offsets and
//!   per-position outcomes; each chunk writes exactly the positions inside
//!   its own 16x16 footprint, which the write zone always allows, and
//!   GTM's per-position determinism makes the overlapping writes agree.
//!   Positions outside the footprint are not evaluated at all - GTM's
//!   sequential per-cube draw order cannot survive that, so each position
//!   draws from its own hash-seeded stream instead (GTM re-seeds
//!   `Xoroshiro(randomSeed)` per position anyway: "fully deterministic
//!   regardless of chunk order"). Same distributions, no chunk-order
//!   coupling; the deviation is documented here and in VALIDATION.
//! - **Noise.** GTM's densities are vanilla's per-world-seeded `Noises`
//!   fields; a native feature sees no noise evaluator and mods cannot add
//!   density functions, so the toggle and the two ridged components are a
//!   self-contained gradient noise (Perlin's improved-noise gradient set,
//!   quintic fade) seeded from the world seed and GTM's salts. The field is
//!   per-world like GTM's; its exact values differ from any Minecraft run -
//!   they cannot, the seed streams differ - while the band structure the
//!   thresholds act on does not. `interpolated()` exists to de-alias
//!   vanilla's integer-lattice evaluation; sampling the continuous noise
//!   directly keeps the same bands.
//! - **Frequency.** A cell places the vein with probability weight/pool,
//!   the full-GTM pool totals transcribed from all 48 vein files (deepslate
//!   340, stone 860); when the lottery misses, GTM would have placed an
//!   ore this slice does not carry, so the cell stays barren - the ported
//!   veins keep GTM's true density in a world missing the rest.
//! - **Substrate.** `WorldGenLayers` matches the vein's layer tag against
//!   the replaced block; the engine's equivalents are the convention tags
//!   `c:ore_bearing_ground/deepslate` and `c:ore_bearing_ground/stone`
//!   (each the single substrate the engine's underground actually has).
//!   `discard_chance_on_air_exposure` 0.0 skips the air check upstream
//!   (`OreVeinUtil.shouldSkipAirCheck`), so none runs here either.
//!
//! The datapack side (`data/gtceu/worldgen/{feature,placed_feature}/`) names
//! these two feature types; [`register`] also declares the biome modifier
//! that attaches them to `underground_ores` for `#minecraft:is_overworld`,
//! the step GTM's decoration hook effectively runs in.

use mod_api::{BlockUpdateFlags, FeatureContext, FeatureError, FeatureType, Registrar, TagKey};

/// GTM's grid: a vein exists per cell of `oreVeinGridSize` x `oreVeinGridSize`
/// chunks, its centre offset within `oreVeinRandomOffset` blocks
/// (`ConfigHolder.WorldGenConfigs.OreVeinConfigs` defaults).
const GRID_SIZE_CHUNKS: i32 = 3;
const RANDOM_OFFSET: i32 = 12;

/// The farthest a vein's cube can reach from its cell's corner block: the
/// largest radius (`ceil(52/2)`) plus the largest centre offset (`+11`, the
/// exclusive top of `nextInt(-12, +12)`).
const MAX_REACH: i32 = 38;

/// One vein definition, transcribed from its `data/gtceu/gtceu/ore_vein/*.json`
/// (the code-side `GTOreVeins` definitions match the jar files exactly).
pub struct VeinSpec {
    /// The vein's registry id - seeds the canonical streams, as GTM's do.
    pub id: &'static str,
    /// The layer's substrate tag name (`WorldGenLayers`: STONE/DEEPSLATE).
    pub substrate_tag: &'static str,
    /// `weight`, against the layer's full overworld pool total (`pool_total`).
    pub weight: u32,
    pub pool_total: u32,
    /// `cluster_size`, a uniform int provider - the diameter of the cube.
    pub cluster_min: i32,
    pub cluster_max: i32,
    /// `density` - the skip roll in `generate` and the re-roll in `placeBlock`.
    pub density: f64,
    /// The generator's `min_y`/`max_y` (also the vein's `height_range`,
    /// uniform absolute, in both files).
    pub min_y: i32,
    pub max_y: i32,
    /// `veininess_threshold`, `edge_roundoff_begin`, `max_edge_roundoff`.
    pub veininess_threshold: f64,
    pub edge_roundoff_begin: f64,
    pub max_edge_roundoff: f64,
    /// `min_richness`/`max_richness` clamped over `veininess_threshold`..
    /// `max_richness_threshold`.
    pub min_richness: f64,
    pub max_richness: f64,
    pub max_richness_threshold: f64,
    /// `rare_block_chance` with the `rare_blocks` mix (copper's is empty:
    /// its 0.02 can never fire - `placeBlock` guards on a non-empty list).
    pub rare_block_chance: f64,
    /// `ore_blocks` in file order - the weighted pick walks cumulative
    /// offsets in order, so order is part of the transcription. Each entry
    /// is (weight, placed block id): the deepslate/stone variant the layer
    /// places (`VeinedVeinGenerator.placeOre` resolves the variant from the
    /// substrate, and the substrate rule pins it per layer).
    pub ores: &'static [(u32, &'static str)],
    pub rares: &'static [(u32, &'static str)],
}

/// `data/gtceu/gtceu/ore_vein/copper.json`: deepslate layer, y -40..10,
/// chalcopyrite(5) iron(2) pyrite(2) copper(2), no rare mix.
pub const COPPER: VeinSpec = VeinSpec {
    id: "gtceu:copper",
    substrate_tag: "c:ore_bearing_ground/deepslate",
    weight: 80,
    pool_total: 340,
    cluster_min: 40,
    cluster_max: 52,
    density: 1.0,
    min_y: -40,
    max_y: 10,
    veininess_threshold: 0.01,
    edge_roundoff_begin: 3.0,
    max_edge_roundoff: 0.1,
    min_richness: 0.7,
    max_richness: 1.0,
    max_richness_threshold: 0.175,
    rare_block_chance: 0.02,
    ores: &[
        (5, "gtceu:deepslate_chalcopyrite_ore"),
        (2, "gtceu:deepslate_iron_ore"),
        (2, "gtceu:deepslate_pyrite_ore"),
        (2, "gtceu:deepslate_copper_ore"),
    ],
    rares: &[],
};

/// `data/gtceu/gtceu/ore_vein/cassiterite.json`: stone layer, y 10..80,
/// tin(4), rare cassiterite(2) at 0.33 (`ore(2, 1)` upstream; the ore block
/// itself carries no count here - blocks place one at a time).
pub const CASSITERITE: VeinSpec = VeinSpec {
    id: "gtceu:cassiterite",
    substrate_tag: "c:ore_bearing_ground/stone",
    weight: 80,
    pool_total: 860,
    cluster_min: 40,
    cluster_max: 52,
    density: 1.0,
    min_y: 10,
    max_y: 80,
    veininess_threshold: 0.01,
    edge_roundoff_begin: 3.0,
    max_edge_roundoff: 0.1,
    min_richness: 0.7,
    max_richness: 1.0,
    max_richness_threshold: 0.175,
    rare_block_chance: 0.33,
    ores: &[(4, "gtceu:tin_ore")],
    rares: &[(2, "gtceu:cassiterite_ore")],
};

// ---------------------------------------------------------------------------
// Deterministic streams: splitmix64, the one draw source every canonical and
// per-position computation derives from. GTM draws xoroshiro; the streams'
// job here is uniform, seed-stable draws, and splitmix64 passes that bar
// while staying a pure function of its seed - which is what lets any chunk
// recompute any cell without coordination.
// ---------------------------------------------------------------------------

const GOLDEN: u64 = 0x9E37_79B9_7F4A_7C15;

/// One splitmix64 step: `state += GOLDEN`, then the avalanche mix.
#[must_use]
pub fn mix64(mut state: u64) -> u64 {
    state = state.wrapping_add(GOLDEN);
    let mut z = state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Fold a small integer triple into one word (FNV-style over the mixes).
#[must_use]
pub fn mix3(a: i32, b: i32, c: i32) -> u64 {
    mix64(
        (a as u64).wrapping_mul(0x1000_0000_01B3)
            ^ ((b as u64) << 21)
            ^ ((c as u64) >> 7)
            ^ 0xCBF2_9CE4_8422_2325,
    )
}

/// A counter-based splitmix64 generator: `next()` advances and returns.
#[derive(Clone, Debug)]
pub struct Rng {
    state: u64,
}

impl Rng {
    #[must_use]
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    pub fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(GOLDEN);
        mix64(self.state)
    }

    /// Uniform in `[0, bound)`; a modulo bias of at most `bound/2^64` - the
    /// bounds here are veins' small integers and one probability threshold.
    pub fn below(&mut self, bound: u64) -> u64 {
        self.next() % bound.max(1)
    }

    /// Uniform in `[0.0, 1.0)`, the top 53 bits - Minecraft's `nextFloat`.
    pub fn float(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// `Mth.clampedMap(value, inMin, inMax, outMin, outMax)`: clamp into the input
/// range, then map linearly onto the output range.
#[must_use]
pub fn clamped_map(value: f64, in_min: f64, in_max: f64, out_min: f64, out_max: f64) -> f64 {
    let clamped = value.clamp(in_min, in_max);
    out_min + (clamped - in_min) / (in_max - in_min) * (out_max - out_min)
}

/// Floor division - Java's `%`-grid test (`chunkPos % 3 == 0`) is divisibility,
/// and floor division is the cell map consistent with negative coordinates.
#[must_use]
pub fn floor_div(a: i32, b: i32) -> i32 {
    a.div_euclid(b)
}

// ---------------------------------------------------------------------------
// The noise field: Perlin's improved-noise gradient set with a quintic fade,
// sampled as a pure function of (lattice seed, position). GTM's densities are
// vanilla's `Noises.ORE_VEININESS`/`_A`/`_B` per-world fields; this stands in
// for them with the same salts' roles (one toggle field, two ridged fields)
// and the same coordinate scales (1.5 for the toggle, 4.0 for the ridged
// pair), seeded from the world seed so the field is per-world like GTM's.
// ---------------------------------------------------------------------------

/// Perlin's 12 gradient directions (edge midpoints of a cube), indexed by a
/// hash - the improved-noise set, so the field's band structure matches what
/// GTM's thresholds were tuned against.
const GRADIENTS: [(f64, f64, f64); 12] = [
    (1.0, 1.0, 0.0),
    (-1.0, 1.0, 0.0),
    (1.0, -1.0, 0.0),
    (-1.0, -1.0, 0.0),
    (1.0, 0.0, 1.0),
    (-1.0, 0.0, 1.0),
    (1.0, 0.0, -1.0),
    (-1.0, 0.0, -1.0),
    (0.0, 1.0, 1.0),
    (0.0, -1.0, 1.0),
    (0.0, 1.0, -1.0),
    (0.0, -1.0, -1.0),
];

/// The quintic fade, `t^3 (6t^2 - 15t + 10)` - vanilla's smoothstep family.
#[must_use]
fn fade(t: f64) -> f64 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// One gradient-noise sample at continuous coordinates `(x, y, z)`, in
/// roughly `[-1, 1]`: dot the fractional offsets against the eight corner
/// gradients (hash-selected), fade-interpolate across the unit cell.
#[must_use]
pub fn gradient_noise(seed: u64, x: f64, y: f64, z: f64) -> f64 {
    let xi = x.floor() as i32;
    let yi = y.floor() as i32;
    let zi = z.floor() as i32;
    let (fx, fy, fz) = (x - xi as f64, y - yi as f64, z - zi as f64);
    let (u, v, w) = (fade(fx), fade(fy), fade(fz));

    // The eight corners' gradient dots, then trilinear interpolation.
    let corner = |dx: i32, dy: i32, dz: i32| -> f64 {
        let h = mix64(seed ^ mix3(xi + dx, yi + dy, zi + dz));
        let g = &GRADIENTS[(h >> 58) as usize % 12];
        g.0 * (fx - dx as f64) + g.1 * (fy - dy as f64) + g.2 * (fz - dz as f64)
    };
    let x00 = lerp(corner(0, 0, 0), corner(1, 0, 0), u);
    let x10 = lerp(corner(0, 1, 0), corner(1, 1, 0), u);
    let x01 = lerp(corner(0, 0, 1), corner(1, 0, 1), u);
    let x11 = lerp(corner(0, 1, 1), corner(1, 1, 1), u);
    lerp(lerp(x00, x10, v), lerp(x01, x11, v), w)
}

/// The three seeded fields: the world seed folds into one salt per field, so
/// the toggle and the ridged pair are independent like GTM's three noises.
#[derive(Clone, Copy, Debug)]
pub struct NoiseField {
    world: u64,
}

impl NoiseField {
    #[must_use]
    pub fn new(world_seed: i64) -> Self {
        Self {
            world: world_seed as u64,
        }
    }

    fn salt(&self, name: &str) -> u64 {
        let mut h = mix64(self.world ^ 0xC7C3_9E37_79B9_7F45);
        for byte in name.bytes() {
            h = mix64(h ^ byte as u64);
        }
        h
    }

    /// The toggle density's noise: GTM samples `ORE_VEININESS` at 1.5/1.5 and
    /// takes its absolute value before any threshold acts.
    #[must_use]
    pub fn toggle_abs(&self, x: i32, y: i32, z: i32, off: [i32; 3]) -> f64 {
        let s = self.salt("vein_toggle");
        gradient_noise(
            s,
            (x + off[0]) as f64 / 1.5,
            (y + off[1]) as f64 / 1.5,
            (z + off[2]) as f64 / 1.5,
        )
        .abs()
    }

    /// The ridged density: `-0.08 + max(|A|, |B|)` at 4/4 (`GTDensityFunctions`
    /// verbatim); `generate` skips the position when it comes out `>= 0`.
    #[must_use]
    pub fn ridged(&self, x: i32, y: i32, z: i32, off: [i32; 3]) -> f64 {
        let a = gradient_noise(
            self.salt("ore_vein_a"),
            (x + off[0]) as f64 / 4.0,
            (y + off[1]) as f64 / 4.0,
            (z + off[2]) as f64 / 4.0,
        )
        .abs();
        let b = gradient_noise(
            self.salt("ore_vein_b"),
            (x + off[0]) as f64 / 4.0,
            (y + off[1]) as f64 / 4.0,
            (z + off[2]) as f64 / 4.0,
        )
        .abs();
        -0.08 + a.max(b)
    }
}

// ---------------------------------------------------------------------------
// The canonical cell derivation: every chunk computes any cell's vein
// identically from (world seed, cell, vein id) - GTM derives its vein's
// stream from the host chunk's random, and this is the cross-chunk-consistent
// equivalent of "one vein per cell, sampled once".
// ---------------------------------------------------------------------------

/// A vein instance as its cell derives it: centre, cube radius and the
/// per-cube noise offsets (`VeinedVeinGenerator.generate`'s local state).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VeinInstance {
    pub centre: [i32; 3],
    pub radius: i32,
    pub offsets: [i32; 3],
    /// The instance's stream seed - every position's own stream mixes with it.
    pub seed: u64,
}

/// The cell's lottery and parameters, in GTM's draw order: the weight
/// threshold first (`OreGenerator.getEntry`'s weighted pick over the layer's
/// pool - the slice's share of it), then the centre offsets
/// (`getVeinCenter`'s `nextInt(-offset, +offset)` pair), then the height
/// (`computeVeinOrigin`'s uniform `height_range` sample, inclusive), then the
/// cluster size (uniform int provider, inclusive), then the three `nextInt(16)`
/// cube offsets. Returns `None` when the cell's weighted lottery lands outside
/// the slice's share - GTM would have placed one of the unported ores there.
#[must_use]
pub fn vein_at_cell(
    spec: &VeinSpec,
    world_seed: i64,
    cell_x: i32,
    cell_z: i32,
) -> Option<VeinInstance> {
    let mut rng = Rng::new(mix64(
        (world_seed as u64) ^ mix3(cell_x, cell_z, 0) ^ fnv(spec.id),
    ));
    // The weighted lottery: u/pool < weight, i.e. u < weight * 2^64 / pool,
    // computed in u128 so the comparison is exact.
    let u = rng.next();
    let bound = ((spec.weight as u128) << 64) / spec.pool_total as u128;
    if (u as u128) >= bound {
        return None;
    }
    let seed = rng.next();
    let cx = cell_x * GRID_SIZE_CHUNKS * 16 + 8 + rng.below(2 * RANDOM_OFFSET as u64) as i32
        - RANDOM_OFFSET;
    let cz = cell_z * GRID_SIZE_CHUNKS * 16 + 8 + rng.below(2 * RANDOM_OFFSET as u64) as i32
        - RANDOM_OFFSET;
    let cy = spec.min_y + rng.below((spec.max_y - spec.min_y + 1) as u64) as i32;
    let size =
        spec.cluster_min + rng.below((spec.cluster_max - spec.cluster_min + 1) as u64) as i32;
    let offsets = [
        rng.below(16) as i32,
        rng.below(16) as i32,
        rng.below(16) as i32,
    ];
    Some(VeinInstance {
        centre: [cx, cy, cz],
        // `Mth.ceil(size / 2.0)`; sizes are positive, so integer ceil
        // division agrees (this toolchain predates `i32::div_ceil`).
        radius: (size + 1) / 2,
        offsets,
        seed,
    })
}

/// FNV-1a over the vein id - the stream-separating constant GTM's registry
/// keys provide implicitly.
#[must_use]
pub fn fnv(s: &str) -> u64 {
    let mut h = 0xCBF2_9CE4_8422_2325u64;
    for b in s.bytes() {
        h = (h ^ u64::from(b)).wrapping_mul(0x1000_0000_01B3);
    }
    h
}

/// The per-position outcome of one candidate cell position, or `None` when a
/// gate skips it - `VeinedVeinGenerator.generate`'s gate chain and
/// `placeBlock`'s re-rolls, in their order, each draw from the position's own
/// stream (`mix` of the instance seed and the coordinates).
#[must_use]
pub fn position_ore(
    spec: &VeinSpec,
    instance: &VeinInstance,
    noise: &NoiseField,
    pos: [i32; 3],
) -> Option<&'static str> {
    // The vein-level Y guard: `generate` skips the whole vein when its centre
    // falls outside the generator's min_y/max_y (the height sampler keeps it
    // inside; the guard stays as transcribed).
    if instance.centre[1] < spec.min_y || instance.centre[1] > spec.max_y {
        return None;
    }
    let mut rng = Rng::new(mix64(instance.seed ^ mix3(pos[0], pos[1], pos[2])));

    let toggle = noise.toggle_abs(pos[0], pos[1], pos[2], instance.offsets);
    let low_y = (spec.max_y - instance.centre[1]).min(instance.centre[1] - spec.min_y);
    let edge_roundoff = clamped_map(
        low_y as f64,
        0.0,
        spec.edge_roundoff_begin,
        -spec.max_edge_roundoff,
        0.0,
    );
    if toggle + edge_roundoff < spec.veininess_threshold {
        return None;
    }
    if rng.float() > spec.density {
        return None;
    }
    if noise.ridged(pos[0], pos[1], pos[2], instance.offsets) >= 0.0 {
        return None;
    }
    let chance = clamped_map(
        toggle,
        spec.veininess_threshold,
        spec.max_richness_threshold,
        spec.min_richness,
        spec.max_richness,
    );
    // `placeBlock`'s draws, in its order from its one Xoroshiro: the density
    // re-roll, then the richness chance, then the rare roll, then the pick.
    if rng.float() > spec.density {
        return None;
    }
    if rng.float() >= chance {
        return None;
    }
    let table = if !spec.rares.is_empty() && rng.float() < spec.rare_block_chance {
        spec.rares
    } else {
        spec.ores
    };
    Some(weighted_pick(&mut rng, table))
}

/// `GTUtil.getRandomItem`: cumulative weight offsets walked in list order
/// against one uniform draw of their total.
#[must_use]
pub fn weighted_pick(rng: &mut Rng, table: &[(u32, &'static str)]) -> &'static str {
    let total: u64 = table.iter().map(|(w, _)| u64::from(*w)).sum();
    let value = rng.below(total);
    let mut cumulative = 0u64;
    for (weight, id) in table {
        cumulative += u64::from(*weight);
        if value < cumulative {
            return id;
        }
    }
    table.last().expect("an empty weight table").1
}

// ---------------------------------------------------------------------------
// The feature type: one registration per vein, an empty config (the spec is
// the transcription, not data), and a place() that walks the cells around the
// chunk and writes the footprint's share of each.
// ---------------------------------------------------------------------------

/// GTM's `VeinedVeinGenerator` as the engine's feature: stateless (the world
/// seed, the cell and the position carry everything), worker-safe.
pub struct OreVeinFeature {
    spec: &'static VeinSpec,
    substrate: TagKey,
}

impl FeatureType for OreVeinFeature {
    fn place(&self, ctx: &mut dyn FeatureContext, origin: [i32; 3]) -> Result<bool, FeatureError> {
        // No world seed, no canonical streams; no dimension match, no vein
        // (`dimension_filter`: both files say the overworld, as the biome
        // modifier's `#minecraft:is_overworld` already gates).
        let Some(world_seed) = ctx.seed() else {
            return Ok(false);
        };
        if ctx.dimension().is_some_and(|d| d != "minecraft:overworld") {
            return Ok(false);
        }
        let noise = NoiseField::new(world_seed);

        // This chunk's footprint - the only positions it writes, so every
        // position lands exactly once across the chunks that see it.
        let fx0 = floor_div(origin[0], 16) * 16;
        let fz0 = floor_div(origin[2], 16) * 16;
        let y_lo = ctx.min_y().unwrap_or(i32::MIN);
        let y_hi = ctx.max_y().unwrap_or(i32::MAX);

        // The ore states, resolved once against the completed registry (the
        // block metadata sees mod blocks; an id nothing registered simply
        // never places).
        let meta_states: Vec<(&'static str, mod_api::BlockState)> = self
            .spec
            .ores
            .iter()
            .chain(self.spec.rares.iter())
            .filter_map(|&(_, id)| {
                let key = ctx.metadata().key(id)?;
                let state = ctx.metadata().default_state(key).ok()?;
                Some((id, state))
            })
            .collect();

        let mut placed = false;
        let cell_lo_x = floor_div(fx0 - MAX_REACH, GRID_SIZE_CHUNKS * 16);
        let cell_hi_x = floor_div(fx0 + 15 + MAX_REACH, GRID_SIZE_CHUNKS * 16);
        let cell_lo_z = floor_div(fz0 - MAX_REACH, GRID_SIZE_CHUNKS * 16);
        let cell_hi_z = floor_div(fz0 + 15 + MAX_REACH, GRID_SIZE_CHUNKS * 16);
        for cx in cell_lo_x..=cell_hi_x {
            for cz in cell_lo_z..=cell_hi_z {
                let Some(instance) = vein_at_cell(self.spec, world_seed, cx, cz) else {
                    continue;
                };
                let r = instance.radius;
                if instance.centre[0] + r < fx0
                    || instance.centre[0] - r > fx0 + 15
                    || instance.centre[2] + r < fz0
                    || instance.centre[2] - r > fz0 + 15
                {
                    continue;
                }
                let x0 = (instance.centre[0] - r).max(fx0);
                let x1 = (instance.centre[0] + r).min(fx0 + 15);
                let z0 = (instance.centre[2] - r).max(fz0);
                let z1 = (instance.centre[2] + r).min(fz0 + 15);
                let y0 = (instance.centre[1] - r).max(y_lo);
                let y1 = (instance.centre[1] + r).min(y_hi);
                for z in z0..=z1 {
                    for y in y0..=y1 {
                        for x in x0..=x1 {
                            let pos = [x, y, z];
                            let Some(id) = position_ore(self.spec, &instance, &noise, pos) else {
                                continue;
                            };
                            // The layer's substrate rule (`canPlaceOre`'s
                            // target test); the air-exposure check never runs
                            // at discard chance 0.
                            if ctx.block_in_tag(pos, self.substrate) != Some(true) {
                                continue;
                            }
                            if !ctx.ensure_can_write(pos) {
                                continue;
                            }
                            let Some((_, state)) = meta_states.iter().find(|(oid, _)| *oid == id)
                            else {
                                continue;
                            };
                            if ctx.set_block(
                                pos,
                                *state,
                                BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS,
                            ) {
                                placed = true;
                            }
                        }
                    }
                }
            }
        }
        Ok(placed)
    }
}

/// Register the two veins and attach them to the overworld biomes' ore step:
/// GTM's hook runs at the tail of `applyBiomeDecoration`, and `underground_ores`
/// is the step this engine decorates ores in.
///
/// The second modifier takes the engine's vanilla-style copper and iron
/// scatter out of the same biomes: GTM places its ores in veins only, and the
/// scatter lives in the biomes' feature descriptions (56 of the 67 prepared
/// biomes list `minecraft:ore_iron_*`, 55 list `minecraft:ore_copper`; one
/// more lists `ore_copper_large`). Removing every step's copy is what the
/// engine's own `remove_features` does with no `steps` key, so ores left in
/// the world come from veins alone. The material-rule half of the scatter
/// (the `ore_vein` sequences) is cut by the world's `gtceu-vein-only-ores`
/// datapack; between the two, no vanilla copper or iron places itself.
pub fn register(r: &mut dyn Registrar) {
    let copper_substrate = r.tag_key(COPPER.substrate_tag);
    let cassiterite_substrate = r.tag_key(CASSITERITE.substrate_tag);
    r.register_feature_type(
        "ore_vein_copper",
        vec![],
        OreVeinFeature {
            spec: &COPPER,
            substrate: copper_substrate,
        },
    );
    r.register_feature_type(
        "ore_vein_cassiterite",
        vec![],
        OreVeinFeature {
            spec: &CASSITERITE,
            substrate: cassiterite_substrate,
        },
    );
    let modifier = mod_api::BiomeModifier {
        biomes: vec!["#minecraft:is_overworld".to_string()],
        operation: mod_api::BiomeModifierOperation::AddFeatures {
            features: vec![
                "gtceu:ore_vein_copper".to_string(),
                "gtceu:ore_vein_cassiterite".to_string(),
            ],
            step: "underground_ores".to_string(),
        },
    };
    r.declare_biome_modifier("ore_veins", modifier)
        .expect("the ore-vein biome modifier is well-formed by construction");
    // No `steps`: the serializer leaves the key out and the engine reads that
    // as every step, which is where each biome happens to list the scatter.
    let scatter_off = mod_api::BiomeModifier {
        biomes: vec!["#minecraft:is_overworld".to_string()],
        operation: mod_api::BiomeModifierOperation::RemoveFeatures {
            features: vec![
                "minecraft:ore_copper".to_string(),
                "minecraft:ore_copper_large".to_string(),
                "minecraft:ore_iron_upper".to_string(),
                "minecraft:ore_iron_middle".to_string(),
                "minecraft:ore_iron_small".to_string(),
            ],
            steps: vec![],
        },
    };
    r.declare_biome_modifier("vanilla_ore_scatter_off", scatter_off)
        .expect("the scatter-off biome modifier is well-formed by construction");
}

// ---------------------------------------------------------------------------
// Tests: the streams and the noise are pinned against an independent Python
// transcription of the same algorithm (same constants, same operation order),
// so a passing suite means the port agrees with that implementation — not
// merely with itself. The vein logic is checked structurally: GTM's shares,
// bounds, gate behaviour and weight walks.
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_streams_match_an_independent_implementation() {
        // splitmix64 reference draws, seed 0.
        let mut rng = Rng::new(0);
        assert_eq!(rng.next(), 0x6e78_9e6a_a1b9_65f4);
        assert_eq!(rng.next(), 0x06C4_5D18_8009_454F);
        assert_eq!(rng.next(), 0xf88b_b8a8_724c_81ec);

        // The float and bounded-draw shapes ride the same stream.
        let mut rng = Rng::new(0);
        assert_eq!(rng.float(), 0.431_527_997_048_509_97);
        assert_eq!(rng.float(), 0.026_433_771_592_597_743);
        let mut rng = Rng::new(0);
        assert_eq!(rng.below(24), 12);
        assert_eq!(rng.below(24), 7);
        assert_eq!(rng.below(24), 4);
        assert_eq!(rng.below(13), 4);
        assert_eq!(rng.below(13), 3);

        // Two other seeds, first draws — and the triple mix's negatives, which
        // sign-extend into the u64 like the reference's two's-complement wrap.
        assert_eq!(Rng::new(1).next(), 0xbeeb_8da1_658e_ec67);
        assert_eq!(
            Rng::new(0xdead_beef_cafe_babe).next(),
            0x491d_fb74_0e50_d43f
        );
        assert_eq!(
            mix3(-7, -3, 9),
            mix64(
                (-7i64 as u64).wrapping_mul(0x1000_0000_01B3)
                    ^ ((-3i64 as u64) << 21)
                    ^ ((9i64 as u64) >> 7)
                    ^ 0xCBF2_9CE4_8422_2325
            )
        );
    }

    #[test]
    fn the_streams_stay_deterministic_and_diverge() {
        let a: Vec<u64> = {
            let mut r = Rng::new(77);
            (0..8).map(|_| r.next()).collect()
        };
        let b: Vec<u64> = {
            let mut r = Rng::new(77);
            (0..8).map(|_| r.next()).collect()
        };
        assert_eq!(a, b, "the same seed replays the same draws");
        let c: Vec<u64> = {
            let mut r = Rng::new(78);
            (0..8).map(|_| r.next()).collect()
        };
        assert_ne!(a, c, "a neighbouring seed diverges everywhere");
        assert!(a.windows(2).all(|w| w[0] != w[1]), "no fixed points");
    }

    #[test]
    fn gradient_noise_matches_the_reference_and_vanishes_on_the_lattice() {
        // The independent implementation's values at fixed points, including
        // one with negative coordinates (the sign-extending triple mix).
        assert_eq!(
            gradient_noise(0x1234_ABCD, 1.5, -2.25, 3.75),
            0.685_302_734_375
        );
        assert_eq!(gradient_noise(0x1234_ABCD, 0.5, 0.5, 0.5), 0.25);
        assert_eq!(
            gradient_noise(0xC7C3_9E37_79B9_7F45, -7.125, 12.0, 9.5),
            0.122_993_469_238_281_25
        );
        // Perlin's defining property: the field is exactly zero on every
        // integer lattice point.
        for (x, y, z) in [(0, 0, 0), (5, -3, 7), (12, 40, -8), (-64, 31, 96)] {
            assert_eq!(gradient_noise(99, x as f64, y as f64, z as f64), 0.0);
        }
    }

    #[test]
    fn gradient_noise_stays_bounded_and_not_degenerate() {
        let mut max = 0.0f64;
        let mut nonzero = 0usize;
        for i in 0..40 {
            for j in 0..40 {
                for k in 0..40 {
                    let v = gradient_noise(7, i as f64 * 0.37, j as f64 * -0.53, k as f64 * 0.91);
                    assert!(v.abs() < 1.5, "the field escaped its band: {v}");
                    if v.abs() > max {
                        max = v.abs();
                    }
                    if v != 0.0 {
                        nonzero += 1;
                    }
                }
            }
        }
        assert!(max > 0.1, "the field is degenerate: max {max}");
        assert!(nonzero > 60_000, "too much of the field is flat: {nonzero}");
    }

    #[test]
    fn the_vein_specs_carry_their_files_transcription() {
        // data/gtceu/gtceu/ore_vein/copper.json, field for field.
        assert_eq!(COPPER.id, "gtceu:copper");
        assert_eq!(COPPER.substrate_tag, "c:ore_bearing_ground/deepslate");
        assert_eq!((COPPER.weight, COPPER.pool_total), (80, 340));
        assert_eq!((COPPER.cluster_min, COPPER.cluster_max), (40, 52));
        assert_eq!(COPPER.density, 1.0);
        assert_eq!((COPPER.min_y, COPPER.max_y), (-40, 10));
        assert_eq!(COPPER.veininess_threshold, 0.01);
        assert_eq!(COPPER.edge_roundoff_begin, 3.0);
        assert_eq!(COPPER.max_edge_roundoff, 0.1);
        assert_eq!((COPPER.min_richness, COPPER.max_richness), (0.7, 1.0));
        assert_eq!(COPPER.max_richness_threshold, 0.175);
        assert_eq!(COPPER.rare_block_chance, 0.02);
        // File order is part of the pick's cumulative walk.
        assert_eq!(
            COPPER.ores,
            &[
                (5, "gtceu:deepslate_chalcopyrite_ore"),
                (2, "gtceu:deepslate_iron_ore"),
                (2, "gtceu:deepslate_pyrite_ore"),
                (2, "gtceu:deepslate_copper_ore"),
            ]
        );
        assert!(COPPER.rares.is_empty());

        // data/gtceu/gtceu/ore_vein/cassiterite.json.
        assert_eq!(CASSITERITE.id, "gtceu:cassiterite");
        assert_eq!(CASSITERITE.substrate_tag, "c:ore_bearing_ground/stone");
        assert_eq!((CASSITERITE.weight, CASSITERITE.pool_total), (80, 860));
        assert_eq!((CASSITERITE.cluster_min, CASSITERITE.cluster_max), (40, 52));
        assert_eq!(CASSITERITE.density, 1.0);
        assert_eq!((CASSITERITE.min_y, CASSITERITE.max_y), (10, 80));
        assert_eq!(CASSITERITE.veininess_threshold, 0.01);
        assert_eq!(CASSITERITE.rare_block_chance, 0.33);
        assert_eq!(CASSITERITE.ores, &[(4, "gtceu:tin_ore")]);
        assert_eq!(CASSITERITE.rares, &[(2, "gtceu:cassiterite_ore")]);
    }

    #[test]
    fn max_reach_covers_every_vein_extent() {
        // The cube reaches `ceil(size/2)` from the centre; the centre reaches
        // `RANDOM_OFFSET - 1` past the cell's middle block. Both veins' worst
        // cases must fit inside MAX_REACH or chunks would clip veins.
        for spec in [&COPPER, &CASSITERITE] {
            let extent = (spec.cluster_max + 1) / 2 + RANDOM_OFFSET - 1;
            assert!(
                extent <= MAX_REACH,
                "{} reaches {extent} > {MAX_REACH}",
                spec.id
            );
        }
    }

    #[test]
    fn the_lottery_holds_gtm_share_within_tolerance() {
        // Over a wide sweep of cells, each vein appears at its file's share of
        // its layer's pool: 80/340 deepslate, 80/860 stone. Cells that miss
        // are the ones GTM would fill with an ore this slice does not carry.
        let count = |spec: &VeinSpec| {
            let mut hits = 0usize;
            let mut total = 0usize;
            for cx in -100..100 {
                for cz in -100..100 {
                    total += 1;
                    if vein_at_cell(spec, 0x5EED, cx, cz).is_some() {
                        hits += 1;
                    }
                }
            }
            hits as f64 / total as f64
        };
        let copper = count(&COPPER);
        let expected = 80.0 / 340.0;
        assert!(
            (copper - expected).abs() < 0.02,
            "copper lottery rate {copper:.4}, expected ~{expected:.4}"
        );
        let cass = count(&CASSITERITE);
        let expected = 80.0 / 860.0;
        assert!(
            (cass - expected).abs() < 0.015,
            "cassiterite lottery rate {cass:.4}, expected ~{expected:.4}"
        );
    }

    #[test]
    fn a_winning_cell_stays_inside_its_bounds_and_is_reproducible() {
        for spec in [&COPPER, &CASSITERITE] {
            let mut found = 0;
            for cx in 0..60 {
                for cz in 0..60 {
                    let Some(inst) = vein_at_cell(spec, 42, cx, cz) else {
                        continue;
                    };
                    found += 1;
                    // The centre: the cell's middle block plus the offset draw.
                    let base_x = cx * GRID_SIZE_CHUNKS * 16 + 8;
                    let base_z = cz * GRID_SIZE_CHUNKS * 16 + 8;
                    assert!(
                        (base_x - RANDOM_OFFSET..=base_x + RANDOM_OFFSET - 1)
                            .contains(&inst.centre[0])
                    );
                    assert!(
                        (base_z - RANDOM_OFFSET..=base_z + RANDOM_OFFSET - 1)
                            .contains(&inst.centre[2])
                    );
                    // The height: uniform over the file's absolute range.
                    assert!((spec.min_y..=spec.max_y).contains(&inst.centre[1]));
                    // The cube: uniform [cluster_min, cluster_max], ceil/2.
                    assert!(
                        (spec.cluster_min.div_ceil_safe(2)..=(spec.cluster_max + 1) / 2)
                            .contains(&inst.radius),
                        "radius {} outside 20..=26",
                        inst.radius
                    );
                    for off in inst.offsets {
                        assert!((0..16).contains(&off));
                    }
                    // Reproducibility: the same cell replays identically.
                    assert_eq!(vein_at_cell(spec, 42, cx, cz), Some(inst));
                }
            }
            assert!(found > 100, "{} found too few cells: {found}", spec.id);
        }
    }

    /// Ceil division for the test's bounds (this toolchain predates
    /// `i32::div_ceil`).
    trait CeilDiv {
        fn div_ceil_safe(self, rhs: i32) -> i32;
    }
    impl CeilDiv for i32 {
        fn div_ceil_safe(self, rhs: i32) -> i32 {
            (self + rhs - 1) / rhs
        }
    }

    #[test]
    fn positions_evaluate_stably_and_only_from_their_tables() {
        let noise = NoiseField::new(0x5EED);
        // Find a copper instance, then evaluate positions inside its cube.
        let inst = (0..200)
            .flat_map(|cx| (0..200).map(move |cz| (cx, cz)))
            .find_map(|(cx, cz)| vein_at_cell(&COPPER, 0x5EED, cx, cz))
            .expect("the sweep finds a vein");
        let c = inst.centre;
        let r = inst.radius;
        for pos in [
            c,
            [c[0] - r, c[1], c[2]],
            [c[0], c[1] + r, c[2]],
            [c[0] + 3, c[1] - 5, c[2] + 7],
        ] {
            let first = position_ore(&COPPER, &inst, &noise, pos);
            for _ in 0..3 {
                assert_eq!(position_ore(&COPPER, &inst, &noise, pos), first);
            }
            if let Some(id) = first {
                assert!(
                    COPPER.ores.iter().any(|(_, oid)| *oid == id),
                    "{id} is not in the copper mix"
                );
            }
        }
        // The rare mix is reachable where the file declares one: cassiterite's
        // positions place cassiterite sometimes and tin the rest.
        let cass_inst = (0..400)
            .flat_map(|cx| (0..400).map(move |cz| (cx, cz)))
            .find_map(|(cx, cz)| vein_at_cell(&CASSITERITE, 99, cx, cz))
            .expect("the sweep finds a vein");
        let cc = cass_inst.centre;
        let mut saw_rare = false;
        let mut saw_common = false;
        for dx in -cass_inst.radius..=cass_inst.radius {
            for dy in -cass_inst.radius..=cass_inst.radius {
                for dz in -cass_inst.radius..=cass_inst.radius {
                    if let Some(id) = position_ore(
                        &CASSITERITE,
                        &cass_inst,
                        &noise,
                        [cc[0] + dx, cc[1] + dy, cc[2] + dz],
                    ) {
                        match id {
                            "gtceu:cassiterite_ore" => saw_rare = true,
                            "gtceu:tin_ore" => saw_common = true,
                            other => panic!("{other} is not in the cassiterite mix"),
                        }
                    }
                }
            }
        }
        assert!(saw_common, "no tin placed from a whole cube");
        assert!(saw_rare, "the 0.33 rare roll never fired in a cube");
    }

    #[test]
    fn the_y_guard_skips_centers_outside_the_layer() {
        let noise = NoiseField::new(1);
        let base = VeinInstance {
            centre: [0, 40, 0],
            radius: 20,
            offsets: [0, 0, 0],
            seed: 42,
        };
        // Inside cassiterite's 10..80 the guard never fires; the position may
        // still be skipped by the noise gates, so only stability is asserted.
        let inside = position_ore(&CASSITERITE, &base, &noise, [3, 41, -2]);
        assert_eq!(
            position_ore(&CASSITERITE, &base, &noise, [3, 41, -2]),
            inside
        );
        // Outside it — below and above — the guard skips unconditionally, the
        // way `generate`'s minY/maxY test does before any draw.
        for y in [9, 81, i32::MIN, i32::MAX] {
            let outside = VeinInstance {
                centre: [0, y, 0],
                ..base
            };
            assert_eq!(
                position_ore(&CASSITERITE, &outside, &noise, [3, 41, -2]),
                None
            );
        }
    }

    #[test]
    fn weighted_pick_follows_the_cumulative_offsets() {
        // The copper mix's shape: 5/11 chalcopyrite, then a quarter each.
        let table: &[(u32, &'static str)] = &[(5, "a"), (2, "b"), (2, "c"), (2, "d")];
        let mut counts = [0usize; 4];
        let mut rng = Rng::new(12_345);
        let draws = 100_000;
        for _ in 0..draws {
            let picked = weighted_pick(&mut rng, table);
            counts[match picked {
                "a" => 0,
                "b" => 1,
                "c" => 2,
                _ => 3,
            }] += 1;
        }
        for (i, weight) in [5u32, 2, 2, 2].into_iter().enumerate() {
            let expected = f64::from(weight) / 11.0;
            let got = counts[i] as f64 / draws as f64;
            assert!(
                (got - expected).abs() < 0.02,
                "weight {weight}: got {got:.4}, expected ~{expected:.4}"
            );
        }
        // Degenerate tables stay degenerate.
        let mut rng = Rng::new(1);
        assert_eq!(weighted_pick(&mut rng, &[(3, "only")]), "only");
    }

    #[test]
    fn floor_division_matches_the_grid_test_for_negative_coordinates() {
        // GTM's `chunkPos % gridSize != 0` skips non-grid chunks; the cell map
        // must be floor division so negative coordinates land in the cells
        // their chunks belong to.
        assert_eq!(floor_div(0, 16), 0);
        assert_eq!(floor_div(15, 16), 0);
        assert_eq!(floor_div(16, 16), 1);
        assert_eq!(floor_div(47, 16), 2);
        assert_eq!(floor_div(-1, 16), -1);
        assert_eq!(floor_div(-16, 16), -1);
        assert_eq!(floor_div(-17, 16), -2);
        assert_eq!(floor_div(-48, 16), -3);
    }
}
