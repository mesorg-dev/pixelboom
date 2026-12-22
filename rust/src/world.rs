use crate::elements::{Element, ElementKind};

const AMBIENT_TEMP: f32 = 22.0;

#[derive(Clone, Copy)]
pub struct Cell {
    pub elem: Element,
    /// Color grain (0..=255), OR for `Element::Clone`, the cloned element ID (0 = unset).
    pub variant: u8,
    /// Lifetime for gases/fire/sparks, burn fuel for thermite/coal/fuse, cooling timer for molten metal.
    pub life: u8,
    /// Electrical charge / conductor cooldown (ticks down cleanly so sparks travel in waves).
    pub charge: u8,
    /// Simulation parity tick.
    pub clock: u8,
}

impl Cell {
    #[inline]
    pub const fn empty() -> Self {
        Self {
            elem: Element::Empty,
            variant: 0,
            life: 0,
            charge: 0,
            clock: 0,
        }
    }

    #[inline]
    pub fn new(elem: Element, variant: u8) -> Self {
        let life = match elem {
            Element::Fire => 22 + (variant % 26),
            Element::Smoke => 65 + (variant % 55),
            Element::Steam => 110 + (variant % 80),
            Element::Spark => 10 + (variant % 8),
            Element::Thermite => 0,
            Element::Coal => 0,
            Element::Fuse => 0,
            Element::MoltenMetal => 160 + (variant % 60),
            _ => 0,
        };
        Self {
            elem,
            variant: if elem == Element::Clone { 0 } else { variant },
            life,
            charge: 0,
            clock: 0,
        }
    }
}

#[derive(Clone)]
pub struct Debris {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub elem: Element,
    pub color: [u8; 3],
    pub life: u8,
    pub is_spark: bool,
}

#[derive(Clone)]
pub struct FlashRing {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    pub max_radius: f32,
    pub life: u8,
    pub max_life: u8,
}

#[derive(Clone)]
struct WorldSnapshot {
    cells: Vec<Cell>,
    temp: Vec<f32>,
}

pub struct World {
    pub width: usize,
    pub height: usize,
    pub cells: Vec<Cell>,
    pub temp: Vec<f32>,
    temp_scratch: Vec<f32>,
    pub rgba: Vec<u8>,
    pub debris: Vec<Debris>,
    pub flashes: Vec<FlashRing>,
    pub gravity_enabled: bool,
    pub active_count: usize,
    pub shake: f32,
    tick: u8,
    frame_counter: u32,
    rng_state: u64,
    snapshot: Option<WorldSnapshot>,
}

impl World {
    pub fn new(width: usize, height: usize) -> Self {
        let len = width * height;
        Self {
            width,
            height,
            cells: vec![Cell::empty(); len],
            temp: vec![AMBIENT_TEMP; len],
            temp_scratch: vec![AMBIENT_TEMP; len],
            rgba: vec![0; len * 4],
            debris: Vec::with_capacity(512),
            flashes: Vec::with_capacity(32),
            gravity_enabled: true,
            active_count: 0,
            shake: 0.0,
            tick: 0,
            frame_counter: 0,
            rng_state: 0x9E37_79B9_7F4A_7C15,
            snapshot: None,
        }
    }

    #[inline]
    pub fn next_rand(&mut self) -> u32 {
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng_state = x;
        (x >> 32) as u32
    }

    #[inline]
    pub fn rand_range(&mut self, max: usize) -> usize {
        if max == 0 {
            0
        } else {
            (self.next_rand() as usize) % max
        }
    }

    #[inline]
    pub fn rand_f32(&mut self) -> f32 {
        (self.next_rand() as f32) / (u32::MAX as f32)
    }

    #[inline]
    pub fn in_bounds(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && (x as usize) < self.width && (y as usize) < self.height
    }

    #[inline]
    pub fn idx(&self, x: usize, y: usize) -> usize {
        y * self.width + x
    }

    #[inline]
    pub fn get(&self, x: i32, y: i32) -> Element {
        if !self.in_bounds(x, y) {
            return Element::Stone;
        }
        self.cells[self.idx(x as usize, y as usize)].elem
    }

    #[inline]
    pub fn get_temp(&self, x: i32, y: i32) -> f32 {
        if !self.in_bounds(x, y) {
            return AMBIENT_TEMP;
        }
        self.temp[self.idx(x as usize, y as usize)]
    }

    pub fn set_cell(&mut self, x: i32, y: i32, elem: Element) {
        if !self.in_bounds(x, y) {
            return;
        }
        let i = self.idx(x as usize, y as usize);
        let v = (self.next_rand() & 0xFF) as u8;
        let mut cell = Cell::new(elem, v);
        cell.clock = self.tick;
        self.cells[i] = cell;
        self.temp[i] = elem.meta().default_temp;
    }

    pub fn set_cell_if_empty(&mut self, x: i32, y: i32, elem: Element) {
        if !self.in_bounds(x, y) {
            return;
        }
        let i = self.idx(x as usize, y as usize);
        if self.cells[i].elem == Element::Empty {
            let v = (self.next_rand() & 0xFF) as u8;
            let mut cell = Cell::new(elem, v);
            cell.clock = self.tick;
            self.cells[i] = cell;
            self.temp[i] = elem.meta().default_temp;
        }
    }

    pub fn clear(&mut self) {
        self.cells.fill(Cell::empty());
        self.temp.fill(AMBIENT_TEMP);
        self.debris.clear();
        self.flashes.clear();
        self.shake = 0.0;
        self.active_count = 0;
    }

    pub fn save_snapshot(&mut self) {
        self.snapshot = Some(WorldSnapshot {
            cells: self.cells.clone(),
            temp: self.temp.clone(),
        });
    }

    pub fn load_snapshot(&mut self) -> bool {
        if let Some(snap) = self.snapshot.clone() {
            self.cells = snap.cells;
            self.temp = snap.temp;
            self.debris.clear();
            self.flashes.clear();
            self.shake = 0.0;
            true
        } else {
            false
        }
    }

    pub fn draw_brush(&mut self, cx: i32, cy: i32, radius: i32, shape: i32, elem: Element, replace: bool) {
        let r = radius.max(0);
        let r2 = r * r;
        let spray = elem.is_powder() || elem.is_liquid() || elem == Element::Fire || elem == Element::Spark;
        for dy in -r..=r {
            for dx in -r..=r {
                if shape == 0 && r > 0 && dx * dx + dy * dy > r2 + r / 2 {
                    continue;
                }
                let x = cx + dx;
                let y = cy + dy;
                if !self.in_bounds(x, y) {
                    continue;
                }
                // Slight natural scatter for large brushes of powders/liquids/sparks
                if elem != Element::Empty && spray && r >= 4 && self.rand_range(100) < 28 {
                    continue;
                }
                let i = self.idx(x as usize, y as usize);
                if elem == Element::Empty || replace || self.cells[i].elem == Element::Empty {
                    let v = (self.next_rand() & 0xFF) as u8;
                    let mut cell = Cell::new(elem, v);
                    cell.clock = self.tick;
                    self.cells[i] = cell;
                    self.temp[i] = elem.meta().default_temp;
                } else if elem == Element::Spark && self.cells[i].elem.conducts_electricity() {
                    self.cells[i].charge = 16;
                } else if elem == Element::Spark && self.cells[i].elem.is_explosive() {
                    self.cells[i].life = 1;
                    self.temp[i] = 520.0;
                }
            }
        }
    }

    pub fn draw_line(
        &mut self,
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
        radius: i32,
        shape: i32,
        elem: Element,
        replace: bool,
    ) {
        let mut x = x0;
        let mut y = y0;
        let dx = (x1 - x0).abs();
        let dy = -(y1 - y0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;

        loop {
            self.draw_brush(x, y, radius, shape, elem, replace);
            if x == x1 && y == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x += sx;
            }
            if e2 <= dx {
                err += dx;
                y += sy;
            }
        }
    }

    pub fn ignite(&mut self, cx: i32, cy: i32, radius: i32) {
        let r = radius.max(1);
        let r2 = r * r;
        for dy in -r..=r {
            for dx in -r..=r {
                if dx * dx + dy * dy > r2 {
                    continue;
                }
                let x = cx + dx;
                let y = cy + dy;
                if !self.in_bounds(x, y) {
                    continue;
                }
                let i = self.idx(x as usize, y as usize);
                let elem = self.cells[i].elem;
                self.temp[i] = self.temp[i].max(650.0);
                match elem {
                    Element::Empty => {
                        if self.rand_range(100) < 55 {
                            self.set_cell(x, y, Element::Fire);
                        }
                    }
                    Element::Metal | Element::Water => {
                        self.cells[i].charge = 16;
                    }
                    Element::Gunpowder | Element::Nitro | Element::C4 => {
                        self.cells[i].life = 1;
                    }
                    Element::Fuse => {
                        if self.cells[i].life == 0 {
                            self.cells[i].life = 14;
                        }
                    }
                    Element::Thermite => {
                        if self.cells[i].life == 0 {
                            self.cells[i].life = 140;
                        }
                    }
                    Element::Coal => {
                        if self.cells[i].life == 0 {
                            self.cells[i].life = 220;
                        }
                    }
                    Element::Wood | Element::Plant | Element::Oil => {
                        if self.cells[i].life == 0 {
                            self.cells[i].life = 35;
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    pub fn explode(&mut self, cx: i32, cy: i32, radius: i32, power: f32, blast_temp: f32) {
        let r = radius.clamp(2, 42);
        let r_f = r as f32;
        self.shake = (self.shake + power * 4.5).min(14.0);

        self.flashes.push(FlashRing {
            x: cx as f32,
            y: cy as f32,
            radius: 1.5,
            max_radius: r_f * 1.45,
            life: 10,
            max_life: 10,
        });

        let mut secondary_blasts: Vec<(i32, i32, Element)> = Vec::new();
        let mut debris_spawned = 0usize;

        for dy in -r..=r {
            for dx in -r..=r {
                let dist_sq = dx * dx + dy * dy;
                let dist = (dist_sq as f32).sqrt();
                if dist > r_f {
                    continue;
                }
                let x = cx + dx;
                let y = cy + dy;
                if !self.in_bounds(x, y) {
                    continue;
                }

                let falloff = 1.0 - (dist / (r_f + 0.5));
                let local_force = power * (0.35 + falloff * 0.95);
                let i = self.idx(x as usize, y as usize);
                let elem = self.cells[i].elem;
                let resist = elem.meta().blast_resistance;

                // Always push intense heat outward
                self.temp[i] = (self.temp[i] + blast_temp * falloff).min(2400.0);

                if elem == Element::Clone || elem == Element::Void {
                    continue;
                }

                // Chain react nearby explosives
                if elem.is_explosive() && !(dx == 0 && dy == 0) {
                    if self.cells[i].life == 0 && (falloff > 0.32 || self.rand_range(100) < 75) {
                        self.cells[i].life = 1 + (dist as u8 / 3).min(4);
                        secondary_blasts.push((x, y, elem));
                    }
                    continue;
                }

                if elem == Element::Empty {
                    let p = self.rand_range(100);
                    if falloff > 0.55 && p < 48 {
                        self.set_cell(x, y, Element::Fire);
                    } else if falloff > 0.25 && p < 22 {
                        self.set_cell(x, y, Element::Smoke);
                    }
                    continue;
                }

                if local_force > resist {
                    // Launch physical debris!
                    if debris_spawned < 36
                        && self.debris.len() < 750
                        && !matches!(elem, Element::Fire | Element::Smoke | Element::Steam | Element::Spark)
                        && self.rand_range(100) < 26
                    {
                        let inv = if dist > 0.1 { 1.0 / dist } else { 0.0 };
                        let nx = if dist > 0.1 { dx as f32 * inv } else { (self.rand_f32() - 0.5) * 2.0 };
                        let ny = if dist > 0.1 { dy as f32 * inv } else { -1.0 };
                        let speed = (1.6 + falloff * 3.8 * power.min(1.8)) * (0.65 + self.rand_f32() * 0.7);
                        let color = if elem == Element::Metal {
                            [255, 196, 108]
                        } else {
                            elem.meta().color
                        };
                        let d_elem = if elem == Element::Stone && self.rand_range(100) < 40 {
                            Element::Sand
                        } else if elem == Element::Metal && self.rand_range(100) < 35 {
                            Element::Rust
                        } else if elem == Element::Glass {
                            Element::Sand
                        } else {
                            elem
                        };
                        let d_life = 24 + (self.rand_range(40) as u8);
                        let d_spark = self.rand_range(100) < 45;
                        self.debris.push(Debris {
                            x: x as f32,
                            y: y as f32,
                            vx: nx * speed,
                            vy: ny * speed - 0.7,
                            elem: d_elem,
                            color,
                            life: d_life,
                            is_spark: d_spark,
                        });
                        debris_spawned += 1;
                    }

                    // Replace carved interior with fire/smoke/empty
                    let roll = self.rand_range(100);
                    if falloff > 0.5 && roll < 65 {
                        self.set_cell(x, y, Element::Fire);
                    } else if falloff > 0.2 && roll < 42 {
                        self.set_cell(x, y, Element::Smoke);
                    } else {
                        self.set_cell(x, y, Element::Empty);
                    }
                } else {
                    // Scorch or ignite surviving edges
                    if elem == Element::Metal && self.rand_range(100) < 35 {
                        self.cells[i].charge = 12;
                    }
                    if matches!(elem, Element::Wood | Element::Plant | Element::Oil) && self.cells[i].life == 0 {
                        self.cells[i].life = 30;
                    }
                    if elem == Element::Fuse && self.cells[i].life == 0 {
                        self.cells[i].life = 10;
                    }
                    if elem == Element::Thermite && self.cells[i].life == 0 {
                        self.cells[i].life = 160;
                    }
                    if elem == Element::Ice {
                        self.set_cell(x, y, Element::Water);
                    }
                }
            }
        }

        // Eject extra bright spark tracers
        let spark_count = (r as usize).clamp(8, 28);
        for _ in 0..spark_count {
            if self.debris.len() >= 820 {
                break;
            }
            let angle = self.rand_f32() * std::f32::consts::TAU;
            let spd = (2.0 + self.rand_f32() * 4.2) * power.min(1.6);
            let d_life = 14 + (self.rand_range(18) as u8);
            self.debris.push(Debris {
                x: cx as f32,
                y: cy as f32,
                vx: angle.cos() * spd,
                vy: angle.sin() * spd - 0.5,
                elem: Element::Fire,
                color: [255, 224, 110],
                life: d_life,
                is_spark: true,
            });
        }

        for (sx, sy, _se) in secondary_blasts {
            let si = self.idx(sx as usize, sy as usize);
            if self.cells[si].elem.is_explosive() {
                self.cells[si].life = self.cells[si].life.max(1);
            }
        }
    }

    pub fn step(&mut self) {
        self.tick = self.tick.wrapping_add(1);
        self.frame_counter = self.frame_counter.wrapping_add(1);
        self.shake *= 0.86;
        if self.shake < 0.08 {
            self.shake = 0.0;
        }

        let w = self.width;
        let h = self.height;
        let cur_tick = self.tick;

        // Collect triggered explosions so nested blasts don't stomp iteration order
        let mut pending_blasts: Vec<(i32, i32, i32, f32, f32)> = Vec::new();

        // Bottom-to-top scan gives crisp gravity settling; alternating X avoids lean bias
        for y_rev in 0..h {
            let y = h - 1 - y_rev;
            let left_to_right = ((y as u32) ^ self.frame_counter) & 1 == 0;
            for x_step in 0..w {
                let x = if left_to_right { x_step } else { w - 1 - x_step };
                let i = y * w + x;
                let cell = self.cells[i];
                if cell.elem == Element::Empty {
                    continue;
                }
                if cell.clock == cur_tick {
                    continue;
                }
                self.cells[i].clock = cur_tick;
                self.update_cell(x as i32, y as i32, &mut pending_blasts);
            }
        }

        // Process detonations triggered this frame
        let limit = pending_blasts.len().min(20);
        for &(bx, by, br, bp, bt) in &pending_blasts[..limit] {
            let i = self.idx(bx as usize, by as usize);
            if self.cells[i].elem.is_explosive() {
                self.set_cell(bx, by, Element::Fire);
            }
            self.explode(bx, by, br, bp, bt);
        }

        self.update_debris();
        self.update_flashes();

        // Heat diffusion every 2nd frame for smooth thermal gradients + fast perf
        if self.frame_counter & 1 == 0 {
            self.diffuse_heat();
        }

        // Update active count periodically (every 4 frames)
        if self.frame_counter & 3 == 0 {
            let mut cnt = 0usize;
            for c in &self.cells {
                if c.elem != Element::Empty {
                    cnt += 1;
                }
            }
            self.active_count = cnt;
        }
    }

    #[inline]
    fn swap(&mut self, x1: i32, y1: i32, x2: i32, y2: i32) {
        let i1 = self.idx(x1 as usize, y1 as usize);
        let i2 = self.idx(x2 as usize, y2 as usize);
        self.cells.swap(i1, i2);
        self.temp.swap(i1, i2);
        self.cells[i1].clock = self.tick;
        self.cells[i2].clock = self.tick;
    }

    fn update_cell(
        &mut self,
        x: i32,
        y: i32,
        pending_blasts: &mut Vec<(i32, i32, i32, f32, f32)>,
    ) {
        let i = self.idx(x as usize, y as usize);
        let mut cell = self.cells[i];
        let elem = cell.elem;
        let t = self.temp[i];

        // 1. Electrical conduction countdown & propagation
        if cell.charge > 0 {
            if cell.charge == 16 && elem.conducts_electricity() {
                // Propagate to orthogonal + diagonal neighbors
                const DIRS: [(i32, i32); 8] = [
                    (1, 0), (-1, 0), (0, 1), (0, -1),
                    (1, 1), (-1, 1), (1, -1), (-1, -1),
                ];
                for (dx, dy) in DIRS {
                    let nx = x + dx;
                    let ny = y + dy;
                    if !self.in_bounds(nx, ny) {
                        continue;
                    }
                    let ni = self.idx(nx as usize, ny as usize);
                    let ne = self.cells[ni].elem;
                    if ne.conducts_electricity() && self.cells[ni].charge == 0 {
                        // Water conducts a bit more sparsely so it sparkles organically
                        if ne == Element::Water && self.rand_range(100) < 35 {
                            continue;
                        }
                        self.cells[ni].charge = 16;
                        self.cells[ni].clock = self.tick;
                        self.temp[ni] = self.temp[ni].max(95.0);
                    } else if ne.is_explosive() && self.cells[ni].life == 0 {
                        self.cells[ni].life = 1;
                    } else if ne == Element::Fuse && self.cells[ni].life == 0 {
                        self.cells[ni].life = 12;
                    } else if ne == Element::Thermite && self.cells[ni].life == 0 {
                        self.cells[ni].life = 160;
                    } else if ne == Element::Oil && self.cells[ni].life == 0 && self.rand_range(100) < 40 {
                        self.cells[ni].life = 28;
                    }
                }
            }
            self.cells[i].charge = cell.charge - 1;
            cell.charge = self.cells[i].charge;
        }

        // 2. Special elements & chemistry
        match elem {
            Element::Void => {
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let nx = x + dx;
                    let ny = y + dy;
                    if self.in_bounds(nx, ny) {
                        let ne = self.get(nx, ny);
                        if !matches!(ne, Element::Empty | Element::Void | Element::Clone) {
                            self.set_cell(nx, ny, Element::Empty);
                        }
                    }
                }
                return;
            }
            Element::Clone => {
                if cell.variant == 0 {
                    for (dx, dy) in [(0, -1), (1, 0), (-1, 0), (0, 1)] {
                        let ne = self.get(x + dx, y + dy);
                        if !matches!(ne, Element::Empty | Element::Clone | Element::Void) && self.in_bounds(x + dx, y + dy) {
                            self.cells[i].variant = ne as u8;
                            break;
                        }
                    }
                } else {
                    let target = Element::from_u8(cell.variant);
                    if self.rand_range(100) < 25 {
                        let dir = self.rand_range(4);
                        let (dx, dy) = match dir {
                            0 => (0, 1),
                            1 => (1, 0),
                            2 => (-1, 0),
                            _ => (0, -1),
                        };
                        let nx = x + dx;
                        let ny = y + dy;
                        if self.in_bounds(nx, ny) && self.get(nx, ny) == Element::Empty {
                            self.set_cell(nx, ny, target);
                        }
                    }
                }
                return;
            }
            Element::Gunpowder => {
                if cell.life > 0 {
                    if cell.life == 1 {
                        pending_blasts.push((x, y, 10, 0.85, 950.0));
                        return;
                    }
                    self.cells[i].life -= 1;
                } else if t > 210.0 || self.has_neighbor(x, y, Element::Fire) || self.has_neighbor(x, y, Element::Lava) || self.has_neighbor(x, y, Element::Spark) {
                    self.cells[i].life = 1;
                    pending_blasts.push((x, y, 10, 0.85, 950.0));
                    return;
                }
            }
            Element::Nitro => {
                if cell.life > 0 {
                    if cell.life == 1 {
                        pending_blasts.push((x, y, 16, 1.38, 1200.0));
                        return;
                    }
                    self.cells[i].life -= 1;
                } else if t > 110.0 || self.has_neighbor(x, y, Element::Fire) || self.has_neighbor(x, y, Element::Lava) || self.has_neighbor(x, y, Element::Spark) {
                    self.cells[i].life = 1;
                    pending_blasts.push((x, y, 16, 1.38, 1200.0));
                    return;
                }
            }
            Element::C4 => {
                if cell.life > 0 {
                    if cell.life == 1 {
                        pending_blasts.push((x, y, 22, 1.72, 1450.0));
                        return;
                    }
                    self.cells[i].life -= 1;
                } else if t > 380.0 || self.has_neighbor(x, y, Element::Fire) || self.has_neighbor(x, y, Element::Lava) || self.has_neighbor(x, y, Element::Spark) {
                    self.cells[i].life = 1;
                    pending_blasts.push((x, y, 22, 1.72, 1450.0));
                    return;
                }
            }
            Element::Fuse => {
                if cell.life == 0 && (t > 180.0 || self.has_neighbor(x, y, Element::Fire) || self.has_neighbor(x, y, Element::Spark) || self.has_neighbor(x, y, Element::Lava)) {
                    self.cells[i].life = 12;
                    cell.life = 12;
                }
                if cell.life > 0 {
                    self.temp[i] = 480.0;
                    if self.rand_range(100) < 40 {
                        self.set_cell_if_empty(x, y - 1, Element::Fire);
                    }
                    if cell.life <= 2 {
                        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, -1), (1, -1), (-1, 1)] {
                            let nx = x + dx;
                            let ny = y + dy;
                            if !self.in_bounds(nx, ny) {
                                continue;
                            }
                            let ni = self.idx(nx as usize, ny as usize);
                            match self.cells[ni].elem {
                                Element::Fuse if self.cells[ni].life == 0 => {
                                    self.cells[ni].life = 12;
                                }
                                Element::Gunpowder | Element::Nitro | Element::C4 => {
                                    self.cells[ni].life = 1;
                                }
                                Element::Thermite if self.cells[ni].life == 0 => {
                                    self.cells[ni].life = 160;
                                }
                                _ => {}
                            }
                        }
                        let next_e = if self.rand_range(100) < 45 { Element::Fire } else { Element::Smoke };
                        self.set_cell(x, y, next_e);
                        return;
                    }
                    self.cells[i].life = cell.life - 1;
                }
                return;
            }
            Element::Thermite => {
                if cell.life == 0 && (t > 420.0 || self.has_neighbor(x, y, Element::Fire) || self.has_neighbor(x, y, Element::Lava) || self.has_neighbor(x, y, Element::Spark)) {
                    self.cells[i].life = 160;
                    cell.life = 160;
                }
                if cell.life > 0 {
                    self.temp[i] = 2100.0;
                    if self.rand_range(100) < 35 {
                        let dx = (self.rand_range(3) as i32) - 1;
                        self.set_cell_if_empty(x + dx, y - 1, Element::Fire);
                    }
                    // Melt straight through Metal, Stone, Sand, Ice, Wood!
                    for (dx, dy) in [(0, 1), (1, 0), (-1, 0), (0, -1)] {
                        let nx = x + dx;
                        let ny = y + dy;
                        if !self.in_bounds(nx, ny) {
                            continue;
                        }
                        let ni = self.idx(nx as usize, ny as usize);
                        let ne = self.cells[ni].elem;
                        self.temp[ni] = self.temp[ni].max(1650.0);
                        match ne {
                            Element::Metal if self.rand_range(100) < 18 => {
                                self.set_cell(nx, ny, Element::MoltenMetal);
                            }
                            Element::Stone if self.rand_range(100) < 10 => {
                                self.set_cell(nx, ny, Element::Lava);
                            }
                            Element::Sand if self.rand_range(100) < 30 => {
                                self.set_cell(nx, ny, Element::Glass);
                            }
                            Element::Wood | Element::Plant if self.rand_range(100) < 55 => {
                                self.set_cell(nx, ny, Element::Fire);
                            }
                            Element::Thermite if self.cells[ni].life == 0 && self.rand_range(100) < 28 => {
                                self.cells[ni].life = 160;
                            }
                            _ => {}
                        }
                    }
                    if cell.life <= 1 {
                        self.set_cell(x, y, Element::MoltenMetal);
                        return;
                    }
                    self.cells[i].life = cell.life - 1;
                }
            }
            Element::Coal => {
                if cell.life == 0 && (t > 280.0 || self.has_neighbor(x, y, Element::Fire) || self.has_neighbor(x, y, Element::Lava)) {
                    self.cells[i].life = 230;
                    cell.life = 230;
                }
                if cell.life > 0 {
                    self.temp[i] = self.temp[i].max(780.0);
                    if self.rand_range(100) < 14 {
                        self.set_cell_if_empty(x, y - 1, Element::Fire);
                    }
                    if self.rand_range(100) < 4 {
                        self.set_cell_if_empty(x, y - 1, Element::Smoke);
                    }
                    if cell.life <= 1 {
                        self.set_cell(x, y, Element::Ash);
                        return;
                    }
                    if self.rand_range(100) < 35 {
                        self.cells[i].life = cell.life - 1;
                    }
                }
            }
            Element::Wood | Element::Plant => {
                if cell.life == 0 && (t > (if elem == Element::Plant { 150.0 } else { 260.0 }) || self.has_neighbor(x, y, Element::Fire) || self.has_neighbor(x, y, Element::Lava)) {
                    self.cells[i].life = if elem == Element::Plant { 26 } else { 65 };
                    cell.life = self.cells[i].life;
                }
                if cell.life > 0 {
                    // Extinguish with water!
                    if self.has_neighbor(x, y, Element::Water) {
                        self.cells[i].life = 0;
                        self.temp[i] = 65.0;
                    } else {
                        self.temp[i] = self.temp[i].max(520.0);
                        if self.rand_range(100) < 28 {
                            let dx = (self.rand_range(3) as i32) - 1;
                            self.set_cell_if_empty(x + dx, y - 1, Element::Fire);
                        }
                        if self.rand_range(100) < 10 {
                            self.set_cell_if_empty(x, y - 1, Element::Smoke);
                        }
                        if cell.life <= 1 {
                            let next = if elem == Element::Wood && self.rand_range(100) < 30 {
                                Element::Coal
                            } else if self.rand_range(100) < 45 {
                                Element::Ash
                            } else {
                                Element::Fire
                            };
                            self.set_cell(x, y, next);
                            return;
                        }
                        if self.rand_range(100) < (if elem == Element::Plant { 65 } else { 32 }) {
                            self.cells[i].life = cell.life - 1;
                        }
                    }
                } else if elem == Element::Plant && self.rand_range(1000) < 8 {
                    // Grow slightly near water!
                    if let Some((wx, wy)) = self.find_neighbor(x, y, Element::Water) {
                        let gx = x + (self.rand_range(3) as i32) - 1;
                        let gy = y - (self.rand_range(2) as i32);
                        if self.in_bounds(gx, gy) && self.get(gx, gy) == Element::Empty {
                            self.set_cell(wx, wy, Element::Empty);
                            self.set_cell(gx, gy, Element::Plant);
                        }
                    }
                }
                return;
            }
            Element::Oil => {
                if cell.life == 0 && (t > 165.0 || self.has_neighbor(x, y, Element::Fire) || self.has_neighbor(x, y, Element::Lava)) {
                    self.cells[i].life = 32;
                    cell.life = 32;
                }
                if cell.life > 0 {
                    self.temp[i] = 740.0;
                    if self.rand_range(100) < 50 {
                        self.set_cell_if_empty(x, y - 1, Element::Fire);
                    }
                    if self.rand_range(100) < 32 {
                        let sx = x + (self.rand_range(3) as i32) - 1;
                        self.set_cell_if_empty(sx, y - 1, Element::Smoke);
                    }
                    if cell.life <= 1 {
                        self.set_cell(x, y, Element::Smoke);
                        return;
                    }
                    if self.rand_range(100) < 60 {
                        self.cells[i].life = cell.life - 1;
                    }
                }
            }
            Element::Metal => {
                if t > 1350.0 && self.rand_range(100) < 12 {
                    self.set_cell(x, y, Element::MoltenMetal);
                    return;
                }
                // Slowly rust if touching water
                if self.has_neighbor(x, y, Element::Water) && self.rand_range(4500) == 0 {
                    self.set_cell(x, y, Element::Rust);
                    return;
                }
                return;
            }
            Element::Sand => {
                if t > 980.0 && self.rand_range(100) < 15 {
                    self.set_cell(x, y, Element::Glass);
                    return;
                }
            }
            Element::Ice => {
                if t > 4.0 || self.has_neighbor(x, y, Element::Fire) || self.has_neighbor(x, y, Element::Lava) {
                    if self.rand_range(100) < if t > 120.0 { 45 } else { 8 } {
                        self.set_cell(x, y, Element::Water);
                        return;
                    }
                }
                return;
            }
            Element::Water => {
                // Extinguish fire / cool lava / boil at high heat
                if t > 105.0 && self.rand_range(100) < 30 {
                    self.set_cell(x, y, Element::Steam);
                    return;
                }
                if let Some((fx, fy)) = self.find_neighbor(x, y, Element::Fire) {
                    self.set_cell(fx, fy, Element::Steam);
                    self.set_cell(x, y, Element::Steam);
                    return;
                }
                if let Some((lx, ly)) = self.find_neighbor(x, y, Element::Lava) {
                    self.set_cell(lx, ly, Element::Stone);
                    self.set_cell(x, y, Element::Steam);
                    return;
                }
                if let Some((mx, my)) = self.find_neighbor(x, y, Element::MoltenMetal) {
                    self.set_cell(mx, my, Element::Metal);
                    self.set_cell(x, y, Element::Steam);
                    return;
                }
            }
            Element::Lava => {
                self.temp[i] = 1280.0;
                if self.rand_range(100) < 6 {
                    self.set_cell_if_empty(x, y - 1, Element::Fire);
                }
                if let Some((sx, sy)) = self.find_neighbor(x, y, Element::Sand) {
                    if self.rand_range(100) < 12 {
                        self.set_cell(sx, sy, Element::Glass);
                    }
                }
                if let Some((ix, iy)) = self.find_neighbor(x, y, Element::Ice) {
                    self.set_cell(ix, iy, Element::Steam);
                    if self.rand_range(100) < 25 {
                        self.set_cell(x, y, Element::Stone);
                        return;
                    }
                }
                if t < 450.0 && self.rand_range(100) < 4 {
                    self.set_cell(x, y, Element::Stone);
                    return;
                }
            }
            Element::MoltenMetal => {
                self.temp[i] = 1480.0;
                if cell.life <= 1 || t < 550.0 {
                    self.set_cell(x, y, Element::Metal);
                    return;
                }
                if self.rand_range(100) < 40 {
                    self.cells[i].life = cell.life - 1;
                }
            }
            Element::Acid => {
                for (dx, dy) in [(0, 1), (1, 0), (-1, 0), (0, -1)] {
                    let nx = x + dx;
                    let ny = y + dy;
                    if !self.in_bounds(nx, ny) {
                        continue;
                    }
                    let ne = self.get(nx, ny);
                    if !ne.is_acid_proof() {
                        let chance = (110 - ne.meta().acid_resistance.min(105) as usize) / 2;
                        if self.rand_range(100) < chance {
                            let next_e = if self.rand_range(100) < 40 { Element::Smoke } else { Element::Empty };
                            self.set_cell(nx, ny, next_e);
                            if self.rand_range(100) < 62 {
                                self.set_cell(x, y, Element::Empty);
                            }
                            return;
                        }
                    }
                }
            }
            Element::Fire => {
                self.temp[i] = self.temp[i].max(620.0);
                // Heat up neighbors
                for (dx, dy) in [(0, -1), (1, 0), (-1, 0), (0, 1)] {
                    let nx = x + dx;
                    let ny = y + dy;
                    if self.in_bounds(nx, ny) {
                        let ni = self.idx(nx as usize, ny as usize);
                        self.temp[ni] = self.temp[ni].max(360.0);
                    }
                }
                if cell.life <= 1 {
                    if self.rand_range(100) < 28 {
                        self.set_cell(x, y, Element::Smoke);
                    } else {
                        self.set_cell(x, y, Element::Empty);
                    }
                    return;
                }
                self.cells[i].life = cell.life - 1;
                let dx = (self.rand_range(3) as i32) - 1;
                let ny = y - 1;
                if self.in_bounds(x + dx, ny) && self.get(x + dx, ny) == Element::Empty {
                    self.swap(x, y, x + dx, ny);
                } else if self.in_bounds(x, ny) && self.get(x, ny) == Element::Empty {
                    self.swap(x, y, x, ny);
                }
                return;
            }
            Element::Spark => {
                // Inject electrical charge into nearby conductors or ignite flammables
                for (dx, dy) in [(0, 1), (1, 0), (-1, 0), (0, -1)] {
                    let nx = x + dx;
                    let ny = y + dy;
                    if !self.in_bounds(nx, ny) {
                        continue;
                    }
                    let ni = self.idx(nx as usize, ny as usize);
                    let ne = self.cells[ni].elem;
                    if ne.conducts_electricity() && self.cells[ni].charge == 0 {
                        self.cells[ni].charge = 16;
                        self.cells[ni].clock = self.tick;
                        self.set_cell(x, y, Element::Empty);
                        return;
                    } else if ne.is_explosive() {
                        self.cells[ni].life = 1;
                        self.set_cell(x, y, Element::Empty);
                        return;
                    } else if ne == Element::Fuse && self.cells[ni].life == 0 {
                        self.cells[ni].life = 12;
                    } else if ne == Element::Thermite && self.cells[ni].life == 0 {
                        self.cells[ni].life = 160;
                    }
                }
                if cell.life <= 1 {
                    self.set_cell(x, y, Element::Empty);
                    return;
                }
                self.cells[i].life = cell.life - 1;
                let dx = (self.rand_range(3) as i32) - 1;
                let dy = (self.rand_range(3) as i32) - 1;
                if self.in_bounds(x + dx, y + dy) && self.get(x + dx, y + dy) == Element::Empty {
                    self.swap(x, y, x + dx, y + dy);
                }
                return;
            }
            Element::Smoke | Element::Steam => {
                if cell.life <= 1 {
                    if elem == Element::Steam && (y < 20 || t < 45.0) && self.rand_range(100) < 35 {
                        self.set_cell(x, y, Element::Water);
                    } else {
                        self.set_cell(x, y, Element::Empty);
                    }
                    return;
                }
                if self.rand_range(100) < 48 {
                    self.cells[i].life = cell.life - 1;
                }
                let dx = (self.rand_range(3) as i32) - 1;
                let ny = y - 1;
                if self.in_bounds(x + dx, ny) && self.get(x + dx, ny) == Element::Empty {
                    self.swap(x, y, x + dx, ny);
                } else if self.in_bounds(x + dx, y) && self.get(x + dx, y) == Element::Empty {
                    self.swap(x, y, x + dx, y);
                }
                return;
            }
            _ => {}
        }

        // 3. Movement physics (Powders & Liquids)
        if !self.gravity_enabled {
            return;
        }

        let kind = elem.kind();
        let my_density = elem.density();

        match kind {
            ElementKind::Powder => {
                let below = self.get(x, y + 1);
                if self.can_displace(below, my_density) {
                    self.swap(x, y, x, y + 1);
                    return;
                }
                let d1 = if self.rand_range(2) == 0 { -1 } else { 1 };
                let d2 = -d1;
                let b1 = self.get(x + d1, y + 1);
                if self.in_bounds(x + d1, y + 1) && self.can_displace(b1, my_density) {
                    self.swap(x, y, x + d1, y + 1);
                } else {
                    let b2 = self.get(x + d2, y + 1);
                    if self.in_bounds(x + d2, y + 1) && self.can_displace(b2, my_density) {
                        self.swap(x, y, x + d2, y + 1);
                    }
                }
            }
            ElementKind::Liquid => {
                // Lava & MoltenMetal flow slower/more viscously
                if matches!(elem, Element::Lava | Element::MoltenMetal) && self.rand_range(100) < 38 {
                    return;
                }
                let below = self.get(x, y + 1);
                if self.can_displace(below, my_density) {
                    self.swap(x, y, x, y + 1);
                    return;
                }
                let d1 = if self.rand_range(2) == 0 { -1 } else { 1 };
                let d2 = -d1;
                let b1 = self.get(x + d1, y + 1);
                if self.in_bounds(x + d1, y + 1) && self.can_displace(b1, my_density) {
                    self.swap(x, y, x + d1, y + 1);
                    return;
                }
                let b2 = self.get(x + d2, y + 1);
                if self.in_bounds(x + d2, y + 1) && self.can_displace(b2, my_density) {
                    self.swap(x, y, x + d2, y + 1);
                    return;
                }
                // Horizontal dispersion
                let spread = match elem {
                    Element::Lava | Element::MoltenMetal => 2,
                    Element::Oil => 3,
                    _ => 5,
                };
                for dir in [d1, d2] {
                    for dist in 1..=spread {
                        let nx = x + dir * dist;
                        if !self.in_bounds(nx, y) {
                            break;
                        }
                        let ne = self.get(nx, y);
                        if ne == Element::Empty || (ne.is_liquid() && ne.density() < my_density) {
                            if dist == 1 || self.get(x + dir, y) == Element::Empty {
                                self.swap(x, y, nx, y);
                                return;
                            }
                        } else {
                            break;
                        }
                    }
                }
            }
            _ => {}
        }
    }

    #[inline]
    fn can_displace(&self, other: Element, my_density: i16) -> bool {
        other == Element::Empty
            || other.is_gas()
            || (other.is_liquid() && other.density() < my_density)
    }

    #[inline]
    fn has_neighbor(&self, x: i32, y: i32, target: Element) -> bool {
        self.find_neighbor(x, y, target).is_some()
    }

    #[inline]
    fn find_neighbor(&self, x: i32, y: i32, target: Element) -> Option<(i32, i32)> {
        for (dx, dy) in [(0, -1), (0, 1), (-1, 0), (1, 0)] {
            let nx = x + dx;
            let ny = y + dy;
            if self.in_bounds(nx, ny) && self.get(nx, ny) == target {
                return Some((nx, ny));
            }
        }
        None
    }

    fn update_debris(&mut self) {
        let mut landed: Vec<(i32, i32, Element)> = Vec::new();
        let w = self.width as i32;
        let h = self.height as i32;
        let grav = if self.gravity_enabled { 0.22 } else { 0.0 };

        let prev = std::mem::take(&mut self.debris);
        let mut keep = Vec::with_capacity(prev.len());
        for mut d in prev {
            d.vy += grav;
            d.vx *= 0.985;
            d.vy *= 0.985;
            let nx = d.x + d.vx;
            let ny = d.y + d.vy;
            let ix = nx.round() as i32;
            let iy = ny.round() as i32;

            if ix < 0 || ix >= w || iy < 0 || iy >= h || d.life <= 1 {
                if !d.is_spark && ix >= 0 && ix < w && iy >= 0 && iy < h {
                    landed.push((ix, iy, d.elem));
                }
                continue;
            }

            let target = self.get(ix, iy);
            if !d.is_spark && target.is_solid() {
                let lx = d.x.round() as i32;
                let ly = d.y.round() as i32;
                if self.in_bounds(lx, ly) {
                    landed.push((lx, ly, d.elem));
                }
                continue;
            }
            // Flying sparks can ignite things they slam into!
            if d.is_spark && target.is_explosive() {
                let ti = self.idx(ix as usize, iy as usize);
                self.cells[ti].life = 1;
                continue;
            }
            if d.is_spark && target == Element::Fuse {
                let ti = self.idx(ix as usize, iy as usize);
                if self.cells[ti].life == 0 {
                    self.cells[ti].life = 12;
                }
                continue;
            }

            d.x = nx;
            d.y = ny;
            d.life -= 1;
            keep.push(d);
        }
        self.debris = keep;

        for (x, y, elem) in landed {
            self.set_cell_if_empty(x, y, elem);
        }
    }

    fn update_flashes(&mut self) {
        self.flashes.retain_mut(|f| {
            if f.life == 0 {
                return false;
            }
            f.life -= 1;
            let p = 1.0 - (f.life as f32 / f.max_life as f32);
            f.radius = 1.5 + f.max_radius * p;
            f.life > 0
        });
    }

    fn diffuse_heat(&mut self) {
        let w = self.width;
        let h = self.height;
        self.temp_scratch.copy_from_slice(&self.temp);

        for y in 1..h - 1 {
            let row = y * w;
            for x in 1..w - 1 {
                let i = row + x;
                let elem = self.cells[i].elem;
                let conduct = match elem {
                    Element::Metal | Element::MoltenMetal => 0.20,
                    Element::Water | Element::Lava => 0.14,
                    Element::Empty => 0.08,
                    _ => 0.10,
                };
                let avg = (self.temp_scratch[i - 1]
                    + self.temp_scratch[i + 1]
                    + self.temp_scratch[i - w]
                    + self.temp_scratch[i + w])
                    * 0.25;
                let cur = self.temp_scratch[i];
                let mut next = cur + (avg - cur) * conduct;
                // Gentle relaxation toward ambient temperature
                if elem != Element::Lava && elem != Element::MoltenMetal {
                    next += (AMBIENT_TEMP - next) * 0.015;
                }
                self.temp[i] = next.clamp(-50.0, 2400.0);
            }
        }
    }

    pub fn render(&mut self, heat_view: bool) {
        let w = self.width;
        let h = self.height;
        let len = w * h;
        if self.rgba.len() != len * 4 {
            self.rgba.resize(len * 4, 255);
        }

        let fc = self.frame_counter;
        for i in 0..len {
            let cell = self.cells[i];
            let t = self.temp[i];
            let o = i * 4;

            if heat_view {
                let (r, g, b) = temp_to_rgb(t);
                if cell.elem == Element::Empty {
                    self.rgba[o] = (r as u16 / 3) as u8;
                    self.rgba[o + 1] = (g as u16 / 3) as u8;
                    self.rgba[o + 2] = (b as u16 / 3) as u8;
                } else {
                    self.rgba[o] = r;
                    self.rgba[o + 1] = g;
                    self.rgba[o + 2] = b;
                }
                self.rgba[o + 3] = 255;
                continue;
            }

            let elem = cell.elem;
            if elem == Element::Empty {
                // Subtle dark studio gradient background
                let y = i / w;
                let bg_boost = ((y * 10) / h) as u8;
                self.rgba[o] = 15 + bg_boost / 2;
                self.rgba[o + 1] = 18 + bg_boost / 2;
                self.rgba[o + 2] = 26 + bg_boost;
                self.rgba[o + 3] = 255;
                continue;
            }

            let meta = elem.meta();
            let mut r = meta.color[0] as i32;
            let mut g = meta.color[1] as i32;
            let mut b = meta.color[2] as i32;

            // Grainy per-pixel texture
            let jitter = meta.color_jitter as i32;
            if jitter > 0 {
                let n = (cell.variant as i32 % (jitter * 2 + 1)) - jitter;
                r += n;
                g += n;
                b += n;
            }

            // Dynamic animations & glows
            match elem {
                Element::Fire => {
                    let frac = (cell.life as f32 / 46.0).clamp(0.0, 1.0);
                    r = 255;
                    g = (70.0 + frac * 185.0) as i32;
                    b = (12.0 + frac * frac * 165.0) as i32;
                }
                Element::Smoke => {
                    let fade = (cell.life as f32 / 90.0).clamp(0.25, 1.0);
                    r = (r as f32 * fade + 18.0 * (1.0 - fade)) as i32;
                    g = (g as f32 * fade + 20.0 * (1.0 - fade)) as i32;
                    b = (b as f32 * fade + 26.0 * (1.0 - fade)) as i32;
                }
                Element::Steam => {
                    let fade = (cell.life as f32 / 140.0).clamp(0.35, 1.0);
                    r = (r as f32 * fade + 22.0 * (1.0 - fade)) as i32;
                    g = (g as f32 * fade + 26.0 * (1.0 - fade)) as i32;
                    b = (b as f32 * fade + 36.0 * (1.0 - fade)) as i32;
                }
                Element::Spark => {
                    r = 255;
                    g = 248;
                    b = 140 + ((fc.wrapping_add(i as u32) & 7) as i32) * 14;
                }
                Element::Lava => {
                    let pulse = (((i as u32).wrapping_add(fc * 3)) & 31) as i32;
                    r = 248;
                    g = 62 + pulse * 3;
                    b = 14 + pulse / 2;
                }
                Element::MoltenMetal => {
                    let pulse = (((i as u32).wrapping_add(fc * 2)) & 15) as i32;
                    r = 255;
                    g = 155 + pulse * 5;
                    b = 45 + pulse * 4;
                }
                Element::Acid => {
                    let shimmer = (((i as u32).wrapping_add(fc * 5)) & 15) as i32;
                    g = (g + shimmer).min(255);
                }
                Element::Water => {
                    let shimmer = (((i as u32).wrapping_add(fc)) & 31) as i32;
                    if shimmer < 2 {
                        r += 24;
                        g += 28;
                        b += 26;
                    }
                }
                Element::Clone => {
                    if cell.variant != 0 {
                        let tc = Element::from_u8(cell.variant).meta().color;
                        r = (r + tc[0] as i32) / 2;
                        g = (g + tc[1] as i32) / 2;
                        b = (b + tc[2] as i32) / 2;
                    }
                }
                Element::Fuse | Element::Thermite | Element::Coal | Element::Wood | Element::Plant | Element::Oil => {
                    if cell.life > 0 {
                        // Burning ember glow!
                        let glow = ((fc.wrapping_add(i as u32) * 13) & 31) as i32;
                        r = 255;
                        g = 145 + glow * 3;
                        b = 40 + glow * 2;
                    }
                }
                _ => {}
            }

            // Thermal incandescence on hot metal/stone/sand
            if t > 380.0 && matches!(elem, Element::Metal | Element::Stone | Element::Sand | Element::Glass) {
                let heat = ((t - 380.0) / 1100.0).clamp(0.0, 1.0);
                r += (heat * 170.0) as i32;
                g += (heat * heat * 90.0) as i32;
                b -= (heat * 60.0) as i32;
            }

            // Electrical highlight on charged conductors!
            if cell.charge >= 12 {
                r = 255;
                g = 248;
                b = 128;
            } else if cell.charge > 6 {
                r += 75;
                g += 70;
                b += 10;
            }

            self.rgba[o] = r.clamp(0, 255) as u8;
            self.rgba[o + 1] = g.clamp(0, 255) as u8;
            self.rgba[o + 2] = b.clamp(0, 255) as u8;
            self.rgba[o + 3] = 255;
        }

        // Overlay flying explosion debris & spark tracers
        for d in &self.debris {
            let x = d.x.round() as i32;
            let y = d.y.round() as i32;
            if self.in_bounds(x, y) {
                let o = self.idx(x as usize, y as usize) * 4;
                if d.is_spark {
                    self.rgba[o] = 255;
                    self.rgba[o + 1] = 235;
                    self.rgba[o + 2] = 120;
                } else {
                    self.rgba[o] = d.color[0];
                    self.rgba[o + 1] = d.color[1];
                    self.rgba[o + 2] = d.color[2];
                }
                self.rgba[o + 3] = 255;
            }
        }

        // Overlay expanding shockwave flash rings
        for f in &self.flashes {
            let alpha = f.life as f32 / f.max_life as f32;
            let cx = f.x as i32;
            let cy = f.y as i32;
            let rad = f.radius.round() as i32;
            let rad_min = (f.radius - 1.8).max(0.0);
            let rad_max = f.radius + 1.2;
            for dy in -rad - 1..=rad + 1 {
                for dx in -rad - 1..=rad + 1 {
                    let dist = ((dx * dx + dy * dy) as f32).sqrt();
                    if dist >= rad_min && dist <= rad_max {
                        let x = cx + dx;
                        let y = cy + dy;
                        if self.in_bounds(x, y) {
                            let o = self.idx(x as usize, y as usize) * 4;
                            self.rgba[o] = (self.rgba[o] as f32 + 255.0 * alpha * 0.75).min(255.0) as u8;
                            self.rgba[o + 1] = (self.rgba[o + 1] as f32 + 210.0 * alpha * 0.65).min(255.0) as u8;
                            self.rgba[o + 2] = (self.rgba[o + 2] as f32 + 120.0 * alpha * 0.45).min(255.0) as u8;
                        }
                    }
                }
            }
        }
    }
}

#[inline]
fn temp_to_rgb(t: f32) -> (u8, u8, u8) {
    if t < 0.0 {
        let f = ((-t) / 40.0).clamp(0.0, 1.0);
        ((20.0 * (1.0 - f)) as u8, (140.0 + 90.0 * f) as u8, 255)
    } else if t < 120.0 {
        let f = (t / 120.0).clamp(0.0, 1.0);
        ((25.0 + f * 95.0) as u8, (55.0 + f * 120.0) as u8, (165.0 - f * 75.0) as u8)
    } else if t < 500.0 {
        let f = ((t - 120.0) / 380.0).clamp(0.0, 1.0);
        ((120.0 + f * 135.0) as u8, (175.0 - f * 50.0) as u8, (90.0 - f * 85.0) as u8)
    } else {
        let f = ((t - 500.0) / 1100.0).clamp(0.0, 1.0);
        (255, (125.0 + f * 130.0) as u8, (f * 230.0) as u8)
    }
}
