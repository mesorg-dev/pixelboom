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
            Element::Steam => 150 + (variant % 95),
            Element::Spark => 10 + (variant % 8),
            Element::Thermite => 0,
            Element::Coal => 0,
            Element::Fuse => 0,
            _ if elem.is_molten_metal() => 180 + (variant % 60),
            _ => 0,
        };
        let norm_variant = match elem {
            Element::Clone => 0,
            Element::Switch => variant & !1, // Start OFF (bit 0 = 0)
            _ if elem.is_logic_node() => variant & 0b0000_0011, // dir bits 0..1, latch bit 2 = 0
            _ => variant,
        };
        Self {
            elem,
            variant: norm_variant,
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
    pub gravity_dir: i8,
    pub border_mode: u8,
    pub ambient_temp: f32,
    pub logic_dir: u8,
    pub logic_state: Vec<u8>,
    logic_prev: Vec<u8>,
    gate_out: Vec<u8>,
    logic_visit: Vec<u32>,
    logic_stamp: u32,
    pub active_count: usize,
    pub shake: f32,
    tick: u8,
    frame_counter: u32,
    rng_state: u64,
    snapshot: Option<WorldSnapshot>,
    undo_stack: Vec<WorldSnapshot>,
    redo_stack: Vec<WorldSnapshot>,
}

const MAX_UNDO_STEPS: usize = 12;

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
            gravity_dir: 1,
            border_mode: 0,
            ambient_temp: AMBIENT_TEMP,
            logic_dir: 0,
            logic_state: vec![0; len],
            logic_prev: vec![0; len],
            gate_out: vec![0; len],
            logic_visit: vec![0; len],
            logic_stamp: 0,
            active_count: 0,
            shake: 0.0,
            tick: 0,
            frame_counter: 0,
            rng_state: 0x9E37_79B9_7F4A_7C15,
            snapshot: None,
            undo_stack: Vec::with_capacity(MAX_UNDO_STEPS),
            redo_stack: Vec::with_capacity(MAX_UNDO_STEPS),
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
            return match self.border_mode {
                1 => Element::Empty,
                2 => {
                    let wx = x.rem_euclid(self.width as i32) as usize;
                    let wy = y.rem_euclid(self.height as i32) as usize;
                    self.cells[self.idx(wx, wy)].elem
                }
                _ => Element::Stone,
            };
        }
        self.cells[self.idx(x as usize, y as usize)].elem
    }

    #[inline]
    pub fn get_temp(&self, x: i32, y: i32) -> f32 {
        if !self.in_bounds(x, y) {
            if self.border_mode == 2 {
                let wx = x.rem_euclid(self.width as i32) as usize;
                let wy = y.rem_euclid(self.height as i32) as usize;
                return self.temp[self.idx(wx, wy)];
            }
            return self.ambient_temp;
        }
        self.temp[self.idx(x as usize, y as usize)]
    }

    #[inline]
    fn make_cell(&mut self, elem: Element) -> Cell {
        let v = if elem.is_logic_node() {
            self.logic_dir & 0b11
        } else {
            (self.next_rand() & 0xFF) as u8
        };
        let mut cell = Cell::new(elem, v);
        cell.clock = self.tick;
        cell
    }

    pub fn set_cell(&mut self, x: i32, y: i32, elem: Element) {
        if !self.in_bounds(x, y) {
            return;
        }
        let i = self.idx(x as usize, y as usize);
        let cell = self.make_cell(elem);
        self.cells[i] = cell;
        self.temp[i] = if elem == Element::Empty {
            self.ambient_temp
        } else {
            elem.meta().default_temp
        };
        self.logic_state[i] = 0;
        self.logic_prev[i] = 0;
        self.gate_out[i] = 0;
    }

    pub fn set_cell_with_dir(&mut self, x: i32, y: i32, elem: Element, dir: u8) {
        self.set_cell(x, y, elem);
        if self.in_bounds(x, y) && elem.is_logic_node() {
            let i = self.idx(x as usize, y as usize);
            self.cells[i].variant = dir & 0b11;
        }
    }

    pub fn set_cell_if_empty(&mut self, x: i32, y: i32, elem: Element) {
        if !self.in_bounds(x, y) {
            return;
        }
        let i = self.idx(x as usize, y as usize);
        if self.cells[i].elem == Element::Empty {
            let cell = self.make_cell(elem);
            self.cells[i] = cell;
            self.temp[i] = elem.meta().default_temp;
        }
    }

    pub fn clear(&mut self) {
        self.cells.fill(Cell::empty());
        self.temp.fill(self.ambient_temp);
        self.logic_state.fill(0);
        self.logic_prev.fill(0);
        self.gate_out.fill(0);
        self.debris.clear();
        self.flashes.clear();
        self.shake = 0.0;
        self.active_count = 0;
    }

    pub fn set_ambient_temp(&mut self, t: f32) {
        self.ambient_temp = t.clamp(-180.0, 400.0);
    }

    pub fn set_border_mode(&mut self, mode: u8) {
        self.border_mode = mode.min(2);
    }

    pub fn set_gravity_dir(&mut self, dir: i8) {
        self.gravity_dir = dir.clamp(-1, 1);
        self.gravity_enabled = self.gravity_dir != 0;
    }

    pub fn set_logic_dir(&mut self, dir: u8) {
        self.logic_dir = dir & 0b11;
    }

    /// Flood-toggles a contiguous Switch pad ON <-> OFF, returning true if toggled.
    pub fn toggle_switch_at(&mut self, cx: i32, cy: i32) -> bool {
        if !self.in_bounds(cx, cy) {
            return false;
        }
        let start_i = self.idx(cx as usize, cy as usize);
        if self.cells[start_i].elem != Element::Switch {
            // Check small radius so finger taps on mobile always hit cleanly!
            let mut found = None;
            for dy in -2..=2 {
                for dx in -2..=2 {
                    let nx = cx + dx;
                    let ny = cy + dy;
                    if self.in_bounds(nx, ny) && self.get(nx, ny) == Element::Switch {
                        found = Some((nx, ny));
                        break;
                    }
                }
                if found.is_some() {
                    break;
                }
            }
            if let Some((fx, fy)) = found {
                return self.toggle_switch_at(fx, fy);
            }
            return false;
        }
        let target_on = (self.cells[start_i].variant & 1) == 0;
        let new_bit: u8 = if target_on { 1 } else { 0 };
        let mut stack = vec![(cx, cy)];
        self.logic_stamp = self.logic_stamp.wrapping_add(1).max(1);
        let stamp = self.logic_stamp;
        self.logic_visit[start_i] = stamp;
        while let Some((x, y)) = stack.pop() {
            let i = self.idx(x as usize, y as usize);
            self.cells[i].variant = (self.cells[i].variant & !1) | new_bit;
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let nx = x + dx;
                let ny = y + dy;
                if !self.in_bounds(nx, ny) {
                    continue;
                }
                let ni = self.idx(nx as usize, ny as usize);
                if self.logic_visit[ni] != stamp && self.cells[ni].elem == Element::Switch {
                    self.logic_visit[ni] = stamp;
                    stack.push((nx, ny));
                }
            }
        }
        true
    }

    pub fn generate_map(&mut self, kind: &str, seed: u64) {
        self.clear();
        self.rng_state = seed.max(0x9E37_79B9_7F4A_7C15);
        let w = self.width as i32;
        let h = self.height as i32;

        match kind {
            "empty" => {}
            "platforms" => {
                // Solid base floor + staggered metal/stone/wood shelves + crucible ledges
                for x in 0..w {
                    for y in (h - 8)..h {
                        self.set_cell(x, y, Element::Stone);
                    }
                }
                let shelves = [
                    (w / 10, h * 3 / 4, w * 4 / 10, Element::Metal),
                    (w * 6 / 10, h * 3 / 4, w * 9 / 10, Element::Metal),
                    (w * 3 / 10, h / 2, w * 7 / 10, Element::Wood),
                    (w / 8, h / 3, w * 3 / 8, Element::Stone),
                    (w * 5 / 8, h / 3, w * 7 / 8, Element::Stone),
                ];
                for (x0, sy, x1, mat) in shelves {
                    for x in x0..=x1 {
                        for dy in 0..4 {
                            self.set_cell(x, sy + dy, mat);
                        }
                    }
                }
                // Scatter some starter ore piles on top ledges
                for x in (w / 8 + 6)..(w / 8 + 20) {
                    for y in (h / 3 - 6)..(h / 3) {
                        self.set_cell(x, y, Element::Copper);
                    }
                }
                for x in (w * 5 / 8 + 6)..(w * 5 / 8 + 20) {
                    for y in (h / 3 - 6)..(h / 3) {
                        self.set_cell(x, y, Element::Tin);
                    }
                }
            }
            "caves" => {
                // Cellular automata organic caves with ore veins, water & lava pockets!
                let mut map = vec![false; (w * h) as usize];
                for y in 0..h {
                    for x in 0..w {
                        let edge = x < 4 || y < 4 || x >= w - 4 || y >= h - 4;
                        map[(y * w + x) as usize] = edge || self.rand_range(100) < 46;
                    }
                }
                let mut next = map.clone();
                for _ in 0..4 {
                    for y in 1..h - 1 {
                        for x in 1..w - 1 {
                            let mut n = 0;
                            for dy in -1..=1 {
                                for dx in -1..=1 {
                                    if map[((y + dy) * w + (x + dx)) as usize] {
                                        n += 1;
                                    }
                                }
                            }
                            next[(y * w + x) as usize] = n >= 5;
                        }
                    }
                    std::mem::swap(&mut map, &mut next);
                }
                for y in 0..h {
                    for x in 0..w {
                        if map[(y * w + x) as usize] {
                            self.set_cell(x, y, Element::Stone);
                        } else if y > h * 4 / 5 && self.rand_range(100) < 35 {
                            self.set_cell(x, y, Element::Lava);
                        } else if y > h / 2 && y < h * 3 / 4 && self.rand_range(100) < 12 {
                            self.set_cell(x, y, Element::Water);
                        }
                    }
                }
                // Embed ore veins (Copper, Tin, Zinc, Gold, Coal)
                let ores = [
                    Element::Copper,
                    Element::Tin,
                    Element::Zinc,
                    Element::Gold,
                    Element::Coal,
                ];
                let vein_count = ((w * h) / 2800).max(12);
                for _ in 0..vein_count {
                    let ox = 6 + self.rand_range((w - 12).max(1) as usize) as i32;
                    let oy = 6 + self.rand_range((h - 12).max(1) as usize) as i32;
                    let r = 3 + self.rand_range(5) as i32;
                    let ore = ores[self.rand_range(ores.len())];
                    for dy in -r..=r {
                        for dx in -r..=r {
                            if dx * dx + dy * dy <= r * r {
                                let nx = ox + dx;
                                let ny = oy + dy;
                                if self.in_bounds(nx, ny) && self.get(nx, ny) == Element::Stone {
                                    self.set_cell(nx, ny, ore);
                                }
                            }
                        }
                    }
                }
            }
            "hills" | _ => {
                // Rolling hills with grass, underground stone, lake & buried ore deposits!
                let p1 = self.rand_f32() * std::f32::consts::TAU;
                let p2 = self.rand_f32() * std::f32::consts::TAU;
                let p3 = self.rand_f32() * std::f32::consts::TAU;
                let water_level = (h as f32 * 0.68) as i32;
                for x in 0..w {
                    let t = x as f32 / w as f32 * std::f32::consts::TAU;
                    let ridge = (t * 2.0 + p1).sin() * 0.12
                        + (t * 5.0 + p2).sin() * 0.045
                        + (t * 9.0 + p3).sin() * 0.018;
                    let ground_y = (h as f32 * (0.64 + ridge)) as i32;
                    for y in 0..h {
                        if y >= ground_y {
                            if y < ground_y + 4 {
                                self.set_cell(x, y, if y > water_level { Element::Sand } else { Element::Plant });
                            } else if y < ground_y + 11 {
                                self.set_cell(x, y, Element::Sand);
                            } else {
                                self.set_cell(x, y, Element::Stone);
                            }
                        } else if y >= water_level {
                            self.set_cell(x, y, Element::Water);
                        }
                    }
                }
                // Scatter buried ore deposits + coal pockets
                let ores = [
                    Element::Copper,
                    Element::Tin,
                    Element::Zinc,
                    Element::Gold,
                    Element::Coal,
                    Element::Oil,
                ];
                let vein_count = ((w * h) / 3600).max(10);
                for _ in 0..vein_count {
                    let ox = 6 + self.rand_range((w - 12).max(1) as usize) as i32;
                    let oy = (h * 3 / 4) + self.rand_range((h / 4 - 4).max(1) as usize) as i32;
                    let r = 3 + self.rand_range(5) as i32;
                    let ore = ores[self.rand_range(ores.len())];
                    for dy in -r..=r {
                        for dx in -r..=r {
                            if dx * dx + dy * dy <= r * r {
                                let nx = ox + dx;
                                let ny = oy + dy;
                                if self.in_bounds(nx, ny) && self.get(nx, ny) == Element::Stone {
                                    self.set_cell(nx, ny, ore);
                                }
                            }
                        }
                    }
                }
            }
        }
        self.save_snapshot();
    }

    /// Compact binary RLE map format (`PBM1`) for persistent save/load on Android & PC.
    pub fn serialize_map(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(16 + self.cells.len() / 4);
        out.extend_from_slice(b"PBM1");
        out.extend_from_slice(&(self.width as u16).to_le_bytes());
        out.extend_from_slice(&(self.height as u16).to_le_bytes());
        out.push(self.border_mode);
        out.push(self.gravity_dir as u8);
        out.extend_from_slice(&self.ambient_temp.to_le_bytes());
        // RLE runs of (elem_u8, variant_u8, count_u16)
        let mut i = 0;
        let len = self.cells.len();
        while i < len {
            let e = self.cells[i].elem as u8;
            let v = self.cells[i].variant;
            let mut run = 1u16;
            while i + (run as usize) < len
                && run < u16::MAX
                && self.cells[i + (run as usize)].elem as u8 == e
                && self.cells[i + (run as usize)].variant == v
            {
                run += 1;
            }
            out.push(e);
            out.push(v);
            out.extend_from_slice(&run.to_le_bytes());
            i += run as usize;
        }
        out
    }

    pub fn deserialize_map(&mut self, data: &[u8]) -> bool {
        if data.len() < 14 || &data[0..4] != b"PBM1" {
            return false;
        }
        let w = u16::from_le_bytes([data[4], data[5]]) as usize;
        let h = u16::from_le_bytes([data[6], data[7]]) as usize;
        if !(64..=640).contains(&w) || !(64..=360).contains(&h) {
            return false;
        }
        let border = data[8].min(2);
        let grav = (data[9] as i8).clamp(-1, 1);
        let amb = f32::from_le_bytes([data[10], data[11], data[12], data[13]]).clamp(-180.0, 400.0);

        let mut new_world = World::new(w, h);
        new_world.set_border_mode(border);
        new_world.set_gravity_dir(grav);
        new_world.set_ambient_temp(amb);
        new_world.temp.fill(amb);

        let mut pos = 14;
        let mut ci = 0;
        let total = w * h;
        while pos + 4 <= data.len() && ci < total {
            let e = Element::from_u8(data[pos]);
            let v = data[pos + 1];
            let run = u16::from_le_bytes([data[pos + 2], data[pos + 3]]) as usize;
            pos += 4;
            for _ in 0..run {
                if ci >= total {
                    break;
                }
                let mut cell = Cell::new(e, v);
                cell.variant = v;
                new_world.cells[ci] = cell;
                new_world.temp[ci] = if e == Element::Empty { amb } else { e.meta().default_temp };
                ci += 1;
            }
        }
        new_world.save_snapshot();
        *self = new_world;
        true
    }

    pub fn save_snapshot(&mut self) {
        self.snapshot = Some(WorldSnapshot {
            cells: self.cells.clone(),
            temp: self.temp.clone(),
        });
    }

    pub fn load_snapshot(&mut self) -> bool {
        if let Some(snap) = self.snapshot.clone() {
            self.push_undo();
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

    pub fn push_undo(&mut self) {
        if self.undo_stack.len() >= MAX_UNDO_STEPS {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(WorldSnapshot {
            cells: self.cells.clone(),
            temp: self.temp.clone(),
        });
        self.redo_stack.clear();
    }

    pub fn undo(&mut self) -> bool {
        if let Some(prev) = self.undo_stack.pop() {
            let cur = WorldSnapshot {
                cells: std::mem::replace(&mut self.cells, prev.cells),
                temp: std::mem::replace(&mut self.temp, prev.temp),
            };
            if self.redo_stack.len() >= MAX_UNDO_STEPS {
                self.redo_stack.remove(0);
            }
            self.redo_stack.push(cur);
            self.debris.clear();
            self.flashes.clear();
            self.shake = 0.0;
            true
        } else {
            false
        }
    }

    pub fn redo(&mut self) -> bool {
        if let Some(next) = self.redo_stack.pop() {
            let cur = WorldSnapshot {
                cells: std::mem::replace(&mut self.cells, next.cells),
                temp: std::mem::replace(&mut self.temp, next.temp),
            };
            if self.undo_stack.len() >= MAX_UNDO_STEPS {
                self.undo_stack.remove(0);
            }
            self.undo_stack.push(cur);
            self.debris.clear();
            self.flashes.clear();
            self.shake = 0.0;
            true
        } else {
            false
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn draw_rect(
        &mut self,
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
        thickness: i32,
        filled: bool,
        elem: Element,
        replace: bool,
    ) {
        let min_x = x0.min(x1).max(0);
        let max_x = x0.max(x1).min(self.width as i32 - 1);
        let min_y = y0.min(y1).max(0);
        let max_y = y0.max(y1).min(self.height as i32 - 1);
        let t = thickness.max(1);
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                let is_edge = x - min_x < t || max_x - x < t || y - min_y < t || max_y - y < t;
                if filled || is_edge {
                    let i = self.idx(x as usize, y as usize);
                    if elem == Element::Empty || replace || self.cells[i].elem == Element::Empty {
                        self.set_cell(x, y, elem);
                    }
                }
            }
        }
    }

    pub fn flood_fill(&mut self, start_x: i32, start_y: i32, elem: Element) -> usize {
        if !self.in_bounds(start_x, start_y) {
            return 0;
        }
        let target = self.get(start_x, start_y);
        if target == elem {
            return 0;
        }
        let w = self.width as i32;
        let h = self.height as i32;
        let mut stack: Vec<(i32, i32)> = Vec::with_capacity(1024);
        stack.push((start_x, start_y));
        let mut filled = 0usize;
        let limit = (self.width * self.height).min(30_000);

        while let Some((x, y)) = stack.pop() {
            if x < 0 || y < 0 || x >= w || y >= h || filled >= limit {
                continue;
            }
            let i = self.idx(x as usize, y as usize);
            if self.cells[i].elem != target {
                continue;
            }
            self.set_cell(x, y, elem);
            filled += 1;
            if x > 0 {
                stack.push((x - 1, y));
            }
            if x + 1 < w {
                stack.push((x + 1, y));
            }
            if y > 0 {
                stack.push((x, y - 1));
            }
            if y + 1 < h {
                stack.push((x, y + 1));
            }
        }
        filled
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
                    let cell = self.make_cell(elem);
                    self.cells[i] = cell;
                    self.temp[i] = if elem == Element::Empty {
                        self.ambient_temp
                    } else {
                        elem.meta().default_temp
                    };
                    self.logic_state[i] = 0;
                    self.logic_prev[i] = 0;
                    self.gate_out[i] = 0;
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
                    Element::Metal
                    | Element::Copper
                    | Element::Tin
                    | Element::Zinc
                    | Element::Gold
                    | Element::Bronze
                    | Element::Brass
                    | Element::Steel
                    | Element::Electrum
                    | Element::Wire
                    | Element::Water
                    | Element::SaltWater
                    | Element::Mercury => {
                        self.cells[i].charge = 16;
                    }
                    Element::Gunpowder | Element::Nitro | Element::C4 | Element::Tnt => {
                        self.cells[i].life = 1;
                    }
                    Element::Firework => {
                        if self.cells[i].life == 0 {
                            self.cells[i].life = 28 + (self.rand_range(22) as u8);
                        }
                    }
                    Element::Napalm => {
                        if self.cells[i].life == 0 {
                            self.cells[i].life = 190;
                        }
                    }
                    Element::Cloud => {
                        self.cells[i].charge = 16;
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
                    Element::Switch => {
                        // Toggling handled at tool level via toggle_switch_at so dragging doesn't strobe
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
                    if elem == Element::Firework && self.cells[i].life == 0 {
                        self.cells[i].life = 24 + (self.rand_range(18) as u8);
                    }
                    if elem == Element::Napalm && self.cells[i].life == 0 {
                        self.cells[i].life = 190;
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

    pub fn firework_burst(&mut self, cx: i32, cy: i32, seed: u8) {
        const PALETTE: [[u8; 3]; 7] = [
            [255, 86, 120],  // coral red
            [255, 224, 92],  // gold
            [92, 245, 255],  // electric cyan
            [140, 255, 110], // neon lime
            [218, 120, 255], // violet
            [255, 152, 64],  // amber
            [255, 120, 220], // magenta
        ];
        let base_col = PALETTE[(seed as usize) % PALETTE.len()];
        let accent_col = PALETTE[((seed as usize) + 3) % PALETTE.len()];
        self.shake = (self.shake + 2.6).min(14.0);
        self.flashes.push(FlashRing {
            x: cx as f32,
            y: cy as f32,
            radius: 1.5,
            max_radius: 18.0,
            life: 10,
            max_life: 10,
        });
        let count = 34usize;
        for idx in 0..count {
            if self.debris.len() >= 900 {
                break;
            }
            let angle = (idx as f32 / count as f32) * std::f32::consts::TAU + (self.rand_f32() - 0.5) * 0.2;
            let spd = 1.8 + self.rand_f32() * 2.8;
            let col = if idx % 3 == 0 { accent_col } else { base_col };
            let life = 24 + (self.rand_range(24) as u8);
            self.debris.push(Debris {
                x: cx as f32,
                y: cy as f32,
                vx: angle.cos() * spd,
                vy: angle.sin() * spd - 0.35,
                elem: Element::Fire,
                color: col,
                life,
                is_spark: true,
            });
        }
        // Small warm puff inside burst center
        for dy in -2..=2 {
            for dx in -2..=2 {
                if dx * dx + dy * dy <= 5 {
                    self.set_cell_if_empty(cx + dx, cy + dy, Element::Fire);
                }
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

        // Bottom-to-top scan for downward gravity, top-to-bottom for inverted gravity!
        for y_rev in 0..h {
            let y = if self.gravity_dir < 0 { y_rev } else { h - 1 - y_rev };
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
                // Drain moving particles at open edges when border_mode == 1
                if self.border_mode == 1
                    && (cell.elem.is_powder() || cell.elem.is_liquid() || cell.elem.is_gas())
                    && (x == 0 || x == w - 1 || y == 0 || y == h - 1)
                {
                    self.set_cell(x as i32, y as i32, Element::Empty);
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

        // Evaluate digital electronics & logic gates every 2nd tick (30 Hz crisp, ultra fast!)
        if self.frame_counter & 1 == 0 {
            self.step_logic();
        }

        // Heat diffusion every frame for responsive thermal conduction (e.g. metal kettle!)
        self.diffuse_heat();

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
    fn dir_vec(dir: u8) -> (i32, i32) {
        match dir & 0b11 {
            0 => (1, 0),  // Right
            1 => (0, 1),  // Down
            2 => (-1, 0), // Left
            _ => (0, -1), // Up
        }
    }

    /// Evaluates DC signal propagation through wires/metals and all logic gate clusters.
    pub fn step_logic(&mut self) {
        let w = self.width;
        let h = self.height;
        let len = w * h;
        if self.logic_state.len() != len {
            self.logic_state.resize(len, 0);
            self.logic_prev.resize(len, 0);
            self.gate_out.resize(len, 0);
            self.logic_visit.resize(len, 0);
        }

        self.logic_prev.copy_from_slice(&self.logic_state);
        self.logic_state.fill(0);

        let battery_high = (self.frame_counter % 44) < 18;
        let mut queue: Vec<(i32, i32)> = Vec::with_capacity(256);
        let mut gate_cells: Vec<(i32, i32)> = Vec::new();

        // 1. Seed signal sources: Switches (ON), Batteries (clock pulse), active gate outputs
        for y in 0..h {
            let row = y * w;
            for x in 0..w {
                let i = row + x;
                let cell = self.cells[i];
                let e = cell.elem;
                if e == Element::Empty {
                    continue;
                }
                if e == Element::Switch && (cell.variant & 1) == 1 {
                    self.logic_state[i] = 1;
                    queue.push((x as i32, y as i32));
                } else if e == Element::Battery && battery_high {
                    self.logic_state[i] = 1;
                    queue.push((x as i32, y as i32));
                } else if e.is_logic_node() {
                    gate_cells.push((x as i32, y as i32));
                    if self.gate_out[i] == 1 {
                        let (ox, oy) = Self::dir_vec(cell.variant);
                        let nx = x as i32 + ox;
                        let ny = y as i32 + oy;
                        if self.in_bounds(nx, ny) {
                            let ni = self.idx(nx as usize, ny as usize);
                            let ne = self.cells[ni].elem;
                            if ne.is_logic_conductor() && self.logic_state[ni] == 0 {
                                self.logic_state[ni] = 1;
                                queue.push((nx, ny));
                            }
                        }
                    }
                }
            }
        }

        // 2. Flood-fill live DC signal across conductors (and forward through Diodes!)
        let mut head = 0;
        while head < queue.len() {
            let (x, y) = queue[head];
            head += 1;
            let i = self.idx(x as usize, y as usize);
            let e = self.cells[i].elem;
            if e == Element::NodeDiode {
                let (ox, oy) = Self::dir_vec(self.cells[i].variant);
                let nx = x + ox;
                let ny = y + oy;
                if self.in_bounds(nx, ny) {
                    let ni = self.idx(nx as usize, ny as usize);
                    let ne = self.cells[ni].elem;
                    if ne.is_logic_conductor() && self.logic_state[ni] == 0 {
                        self.logic_state[ni] = 1;
                        queue.push((nx, ny));
                    }
                }
                continue;
            }
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let nx = x + dx;
                let ny = y + dy;
                if !self.in_bounds(nx, ny) {
                    continue;
                }
                let ni = self.idx(nx as usize, ny as usize);
                let ne = self.cells[ni].elem;
                if ne.is_logic_conductor() && self.logic_state[ni] == 0 {
                    self.logic_state[ni] = 1;
                    queue.push((nx, ny));
                } else if ne == Element::NodeDiode && self.logic_state[ni] == 0 {
                    // Enter diode only from non-output side!
                    let (ox, oy) = Self::dir_vec(self.cells[ni].variant);
                    if !(dx == -ox && dy == -oy) {
                        self.logic_state[ni] = 1;
                        queue.push((nx, ny));
                    }
                } else if self.logic_prev[i] == 0 {
                    // Rising edge triggers explosives / fireworks / fuses / clouds!
                    if ne.is_explosive() && self.cells[ni].life == 0 {
                        self.cells[ni].life = 1;
                    } else if ne == Element::Firework && self.cells[ni].life == 0 {
                        self.cells[ni].life = 28 + (self.rand_range(20) as u8);
                    } else if ne == Element::Fuse && self.cells[ni].life == 0 {
                        self.cells[ni].life = 12;
                    } else if ne == Element::Thermite && self.cells[ni].life == 0 {
                        self.cells[ni].life = 160;
                    } else if ne == Element::Cloud {
                        self.cells[ni].charge = 16;
                    }
                }
            }
        }

        // 3. Evaluate each connected logic gate cluster (AND, OR, NOT, XOR, Latch, Diode)
        if gate_cells.is_empty() {
            return;
        }
        self.logic_stamp = self.logic_stamp.wrapping_add(1).max(1);
        let cluster_stamp = self.logic_stamp;
        let mut cluster_buf: Vec<(i32, i32)> = Vec::new();
        let mut input_coords: Vec<(i32, i32)> = Vec::new();

        for (gx, gy) in gate_cells {
            let gi = self.idx(gx as usize, gy as usize);
            if self.logic_visit[gi] == cluster_stamp {
                continue;
            }
            let gate_elem = self.cells[gi].elem;
            if gate_elem == Element::NodeDiode {
                self.gate_out[gi] = self.logic_state[gi];
                self.logic_visit[gi] = cluster_stamp;
                continue;
            }

            let gate_dir = self.cells[gi].variant & 0b11;
            let (ox, oy) = Self::dir_vec(gate_dir);

            // Flood-collect the gate cluster of identical gate type
            cluster_buf.clear();
            input_coords.clear();
            let mut stack = vec![(gx, gy)];
            self.logic_visit[gi] = cluster_stamp;
            while let Some((cx, cy)) = stack.pop() {
                cluster_buf.push((cx, cy));
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let nx = cx + dx;
                    let ny = cy + dy;
                    if !self.in_bounds(nx, ny) {
                        continue;
                    }
                    let ni = self.idx(nx as usize, ny as usize);
                    let ne = self.cells[ni].elem;
                    if ne == gate_elem {
                        if self.logic_visit[ni] != cluster_stamp {
                            self.logic_visit[ni] = cluster_stamp;
                            stack.push((nx, ny));
                        }
                    } else if ne.is_logic_conductor() || ne == Element::Switch || ne == Element::Battery || ne.is_logic_node() {
                        // Ignore output side so a gate never reads its own output wire!
                        if !(dx == ox && dy == oy) {
                            input_coords.push((nx, ny));
                        }
                    }
                }
            }

            // Count distinct connected input port clusters touching this gate's input sides
            self.logic_stamp = self.logic_stamp.wrapping_add(1).max(1);
            let port_stamp = self.logic_stamp;
            let mut total_ports = 0usize;
            let mut active_ports = 0usize;
            let mut prev_active_ports = 0usize;

            for &(ix, iy) in &input_coords {
                let ii = self.idx(ix as usize, iy as usize);
                if self.logic_visit[ii] == port_stamp {
                    continue;
                }
                total_ports += 1;
                let mut port_on = false;
                let mut port_prev = false;
                let mut pstack = vec![(ix, iy)];
                self.logic_visit[ii] = port_stamp;
                while let Some((px, py)) = pstack.pop() {
                    let pi = self.idx(px as usize, py as usize);
                    if self.logic_state[pi] == 1 {
                        port_on = true;
                    }
                    if self.logic_prev[pi] == 1 {
                        port_prev = true;
                    }
                    // Group touching input pixels into one port (bounded tiny BFS on perimeter!)
                    for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                        let nx = px + dx;
                        let ny = py + dy;
                        if !self.in_bounds(nx, ny) {
                            continue;
                        }
                        if input_coords.contains(&(nx, ny)) {
                            let ni = self.idx(nx as usize, ny as usize);
                            if self.logic_visit[ni] != port_stamp {
                                self.logic_visit[ni] = port_stamp;
                                pstack.push((nx, ny));
                            }
                        }
                    }
                }
                if port_on {
                    active_ports += 1;
                }
                if port_prev {
                    prev_active_ports += 1;
                }
            }

            let out_val: u8 = match gate_elem {
                Element::NodeAnd => {
                    if total_ports >= 2 && active_ports == total_ports { 1 } else { 0 }
                }
                Element::NodeOr => {
                    if active_ports >= 1 { 1 } else { 0 }
                }
                Element::NodeNot => {
                    if active_ports == 0 { 1 } else { 0 }
                }
                Element::NodeXor => {
                    if active_ports % 2 == 1 { 1 } else { 0 }
                }
                Element::NodeLatch => {
                    // T-Flip-Flop: toggles stored bit (variant & 4) on rising edge!
                    let first_i = self.idx(cluster_buf[0].0 as usize, cluster_buf[0].1 as usize);
                    let mut latched = (self.cells[first_i].variant & 4) != 0;
                    if active_ports > 0 && prev_active_ports == 0 {
                        latched = !latched;
                    }
                    let bit = if latched { 4u8 } else { 0u8 };
                    for &(cx, cy) in &cluster_buf {
                        let ci = self.idx(cx as usize, cy as usize);
                        self.cells[ci].variant = (self.cells[ci].variant & !4) | bit;
                    }
                    if latched { 1 } else { 0 }
                }
                _ => 0,
            };

            for &(cx, cy) in &cluster_buf {
                let ci = self.idx(cx as usize, cy as usize);
                self.gate_out[ci] = out_val;
            }
        }
    }

    #[inline]
    fn swap(&mut self, x1: i32, y1: i32, x2: i32, y2: i32) {
        let (ax, ay) = if self.border_mode == 2 {
            (x1.rem_euclid(self.width as i32), y1.rem_euclid(self.height as i32))
        } else {
            (x1, y1)
        };
        let (bx, by) = if self.border_mode == 2 {
            (x2.rem_euclid(self.width as i32), y2.rem_euclid(self.height as i32))
        } else {
            (x2, y2)
        };
        if !self.in_bounds(ax, ay) || !self.in_bounds(bx, by) {
            return;
        }
        let i1 = self.idx(ax as usize, ay as usize);
        let i2 = self.idx(bx as usize, by as usize);
        self.cells.swap(i1, i2);
        self.temp.swap(i1, i2);
        self.logic_state.swap(i1, i2);
        self.logic_prev.swap(i1, i2);
        self.gate_out.swap(i1, i2);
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
                        if ne == Element::Battery {
                            continue;
                        }
                        self.cells[ni].charge = 16;
                        self.cells[ni].clock = self.tick;
                        self.temp[ni] = self.temp[ni].max(95.0);
                    } else if ne.is_explosive() && self.cells[ni].life == 0 {
                        self.cells[ni].life = 1;
                    } else if ne == Element::Firework && self.cells[ni].life == 0 {
                        self.cells[ni].life = 28 + (self.rand_range(20) as u8);
                    } else if ne == Element::Cloud {
                        self.cells[ni].charge = 16;
                    } else if ne == Element::Fuse && self.cells[ni].life == 0 {
                        self.cells[ni].life = 12;
                    } else if ne == Element::Thermite && self.cells[ni].life == 0 {
                        self.cells[ni].life = 160;
                    } else if ne == Element::Oil && self.cells[ni].life == 0 && self.rand_range(100) < 40 {
                        self.cells[ni].life = 28;
                    } else if ne == Element::Napalm && self.cells[ni].life == 0 {
                        self.cells[ni].life = 190;
                    }
                }
            }
            self.cells[i].charge = cell.charge - 1;
            cell.charge = self.cells[i].charge;
        }

        // 2. Special elements & chemistry
        if elem == Element::Switch || elem == Element::Wire || elem == Element::Lamp || elem.is_logic_node() {
            return;
        }
        if let Some((molten_e, melt_t)) = elem.molten_form() {
            if t >= melt_t && self.rand_range(100) < 18 {
                let cur_t = t.max(melt_t + 80.0);
                self.set_cell(x, y, molten_e);
                self.temp[i] = cur_t;
                return;
            }
            if elem == Element::Metal && self.has_neighbor(x, y, Element::Water) && self.rand_range(9000) == 0 {
                self.set_cell(x, y, Element::Rust);
                return;
            }
            return;
        }
        if let Some((solid_e, freeze_t)) = elem.solid_form() {
            // 1. Alloy smelting with adjacent molten metals or coal (for Steel)!
            for (dx, dy) in [(0, 1), (1, 0), (-1, 0), (0, -1)] {
                let nx = x + dx;
                let ny = y + dy;
                if !self.in_bounds(nx, ny) {
                    continue;
                }
                let ni = self.idx(nx as usize, ny as usize);
                let ne = self.cells[ni].elem;
                if let Some(alloy_molten) = elem.alloy_with(ne) {
                    let alloy_t = t.max(self.temp[ni]).max(alloy_molten.meta().default_temp);
                    self.set_cell(x, y, alloy_molten);
                    self.temp[i] = alloy_t;
                    self.set_cell(nx, ny, alloy_molten);
                    self.temp[ni] = alloy_t;
                    // Brief bright smelting spark puff above the crucible!
                    if self.in_bounds(x, y - 1) && self.get(x, y - 1) == Element::Empty && self.rand_range(100) < 35 {
                        self.set_cell(x, y - 1, Element::Spark);
                    }
                    return;
                }
                // Quench molten metal directly into solid ingot on Water / Ln2 contact!
                if matches!(ne, Element::Water | Element::SaltWater | Element::Ln2) {
                    self.set_cell(x, y, solid_e);
                    self.temp[i] = 160.0;
                    self.set_cell(nx, ny, Element::Steam);
                    self.temp[ni] = 130.0;
                    return;
                }
            }
            // 2. Solidify naturally when cooled below freezing temperature!
            if t < freeze_t {
                self.set_cell(x, y, solid_e);
                self.temp[i] = t.max(self.ambient_temp);
                return;
            }
            // Fall through so molten metals flow smoothly as viscous liquids!
        } else {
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
            Element::Tnt => {
                if cell.life > 0 {
                    if cell.life == 1 {
                        pending_blasts.push((x, y, 26, 1.9, 1550.0));
                        return;
                    }
                    self.cells[i].life -= 1;
                } else if t > 260.0 || self.has_neighbor(x, y, Element::Fire) || self.has_neighbor(x, y, Element::Lava) || self.has_neighbor(x, y, Element::Spark) {
                    self.cells[i].life = 4;
                }
                return;
            }
            Element::Battery => {
                // Periodically emit electrical pulses into touching conductors & ignitables!
                let phase = self.frame_counter.wrapping_add((x as u32) * 3).wrapping_add((y as u32) * 5);
                if phase % 16 == 0 {
                    self.cells[i].charge = 15;
                    for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                        let nx = x + dx;
                        let ny = y + dy;
                        if !self.in_bounds(nx, ny) {
                            continue;
                        }
                        let ni = self.idx(nx as usize, ny as usize);
                        let ne = self.cells[ni].elem;
                        if ne.conducts_electricity() && ne != Element::Battery && self.cells[ni].charge == 0 {
                            self.cells[ni].charge = 16;
                            self.cells[ni].clock = self.tick;
                        } else if ne == Element::Fuse && self.cells[ni].life == 0 {
                            self.cells[ni].life = 12;
                        } else if ne == Element::Firework && self.cells[ni].life == 0 {
                            self.cells[ni].life = 28 + (self.rand_range(20) as u8);
                        } else if ne == Element::Cloud {
                            self.cells[ni].charge = 16;
                        }
                    }
                }
                return;
            }
            Element::Firework => {
                if cell.life == 0
                    && (t > 190.0
                        || self.has_neighbor(x, y, Element::Fire)
                        || self.has_neighbor(x, y, Element::Lava)
                        || self.has_neighbor(x, y, Element::Spark))
                {
                    let fuse = 26 + (self.rand_range(24) as u8);
                    self.cells[i].life = fuse;
                    cell.life = fuse;
                }
                if cell.life > 0 {
                    if cell.life <= 1 || y <= 4 {
                        self.firework_burst(x, y, cell.variant);
                        self.set_cell(x, y, Element::Fire);
                        return;
                    }
                    self.cells[i].life = cell.life - 1;
                    let drift = (self.rand_range(3) as i32) - 1;
                    let tx = x + if self.rand_range(100) < 35 { drift } else { 0 };
                    let ty = y - 1;
                    if self.in_bounds(tx, ty) {
                        let above = self.get(tx, ty);
                        if above == Element::Empty || above.is_gas() {
                            self.set_cell(x, y, Element::Empty);
                            let ti = self.idx(tx as usize, ty as usize);
                            self.cells[ti] = Cell {
                                elem: Element::Firework,
                                variant: cell.variant,
                                life: cell.life - 1,
                                charge: 0,
                                clock: self.tick,
                            };
                            self.temp[ti] = 420.0;
                            if self.rand_range(100) < 75 {
                                self.set_cell(x, y, Element::Fire);
                            }
                            return;
                        } else if above.is_solid() {
                            // Hit ceiling — burst!
                            self.firework_burst(x, y, cell.variant);
                            self.set_cell(x, y, Element::Fire);
                            return;
                        }
                    }
                    // Also allow falling/rising step if not launched yet
                    return;
                }
            }
            Element::Napalm => {
                if cell.life == 0
                    && (t > 125.0
                        || self.has_neighbor(x, y, Element::Fire)
                        || self.has_neighbor(x, y, Element::Lava)
                        || self.has_neighbor(x, y, Element::Spark))
                {
                    self.cells[i].life = 190;
                    cell.life = 190;
                }
                if cell.life > 0 {
                    self.temp[i] = self.temp[i].max(1080.0);
                    if self.rand_range(100) < 62 {
                        let fx = x + (self.rand_range(3) as i32) - 1;
                        self.set_cell_if_empty(fx, y - 1, Element::Fire);
                    }
                    if self.rand_range(100) < 18 {
                        let sx = x + (self.rand_range(3) as i32) - 1;
                        self.set_cell_if_empty(sx, y - 1, Element::Smoke);
                    }
                    if cell.life <= 1 {
                        self.set_cell(x, y, Element::Smoke);
                        return;
                    }
                    if self.rand_range(100) < 16 {
                        self.cells[i].life = cell.life - 1;
                    }
                }
            }
            Element::Ln2 => {
                // Ultra-cold liquid nitrogen (-196°C) freezes water, cools lava & steam!
                self.temp[i] = self.temp[i].min(-175.0);
                for (dx, dy) in [(0, 1), (1, 0), (-1, 0), (0, -1)] {
                    let nx = x + dx;
                    let ny = y + dy;
                    if !self.in_bounds(nx, ny) {
                        continue;
                    }
                    let ni = self.idx(nx as usize, ny as usize);
                    self.temp[ni] = self.temp[ni].min(-80.0);
                    let ne = self.cells[ni].elem;
                    match ne {
                        Element::Water => {
                            self.set_cell(nx, ny, Element::Ice);
                            self.temp[ni] = -25.0;
                        }
                        Element::SaltWater => {
                            if self.rand_range(100) < 40 {
                                self.set_cell(nx, ny, Element::Ice);
                                self.temp[ni] = -28.0;
                            }
                        }
                        Element::Lava => {
                            self.set_cell(nx, ny, Element::Stone);
                            self.set_cell(x, y, Element::Steam);
                            self.temp[i] = -30.0;
                            return;
                        }
                        Element::MoltenMetal => {
                            self.set_cell(nx, ny, Element::Metal);
                            self.set_cell(x, y, Element::Steam);
                            self.temp[i] = -30.0;
                            return;
                        }
                        Element::Fire => {
                            self.set_cell(nx, ny, Element::Steam);
                            self.temp[ni] = -20.0;
                        }
                        Element::Steam => {
                            self.set_cell(nx, ny, Element::Water);
                            self.temp[ni] = 2.0;
                        }
                        _ => {}
                    }
                }
                // Slowly release wispy cold mist on exposed surface
                if self.in_bounds(x, y - 1) && self.get(x, y - 1) == Element::Empty && self.rand_range(1000) < 6 {
                    self.set_cell(x, y - 1, Element::Steam);
                    let ai = self.idx(x as usize, (y - 1) as usize);
                    self.temp[ai] = -40.0;
                    self.cells[ai].life = 35;
                }
            }
            Element::Salt => {
                // Dissolve in fresh water -> SaltWater; melt ice -> Water!
                if let Some((wx, wy)) = self.find_neighbor(x, y, Element::Water) {
                    if self.rand_range(100) < 35 {
                        self.set_cell(wx, wy, Element::SaltWater);
                        self.set_cell(x, y, Element::Empty);
                        return;
                    }
                }
                if let Some((ix, iy)) = self.find_neighbor(x, y, Element::Ice) {
                    if self.rand_range(100) < 12 {
                        self.set_cell(ix, iy, Element::Water);
                        self.set_cell(x, y, Element::SaltWater);
                        return;
                    }
                }
            }
            Element::SaltWater => {
                // Boils at slightly higher temp (102°C) and leaves Salt residue!
                if t >= 102.0 {
                    let boil_chance = if t > 180.0 { 55 } else if t > 130.0 { 28 } else { 12 };
                    if self.rand_range(100) < boil_chance {
                        let steam_temp = t.clamp(112.0, 145.0);
                        if self.rand_range(100) < 28 {
                            self.set_cell(x, y, Element::Salt);
                            self.set_cell_if_empty(x, y - 1, Element::Steam);
                        } else {
                            self.set_cell(x, y, Element::Steam);
                            self.temp[i] = steam_temp;
                        }
                        return;
                    }
                }
                if t > 38.0 && self.in_bounds(x, y - 1) && self.get(x, y - 1) == Element::SaltWater {
                    let ai = self.idx(x as usize, (y - 1) as usize);
                    if t > self.temp[ai] + 8.0 && self.rand_range(100) < 48 {
                        self.swap(x, y, x, y - 1);
                        return;
                    }
                }
                if let Some((fx, fy)) = self.find_neighbor(x, y, Element::Fire) {
                    self.set_cell(fx, fy, Element::Steam);
                    let next_e = if self.rand_range(100) < 25 { Element::Salt } else { Element::Steam };
                    self.set_cell(x, y, next_e);
                    return;
                }
                if let Some((lx, ly)) = self.find_neighbor(x, y, Element::Lava) {
                    self.set_cell(lx, ly, Element::Stone);
                    let next_e = if self.rand_range(100) < 25 { Element::Salt } else { Element::Steam };
                    self.set_cell(x, y, next_e);
                    return;
                }
            }
            Element::Mercury => {
                // Ultra-dense liquid metal: conducts heat & electricity cleanly, sinks under almost everything!
            }
            Element::Cloud => {
                // Fluffy storm cloud: drifts sideways, rains Water, fires Spark lightning if charged!
                if cell.charge > 10 && self.rand_range(100) < 25 {
                    let mut ly = y + 1;
                    let mut lx = x;
                    for _ in 0..10 {
                        if !self.in_bounds(lx, ly) {
                            break;
                        }
                        let below = self.get(lx, ly);
                        if below == Element::Empty || below == Element::Cloud {
                            if below == Element::Empty {
                                self.set_cell(lx, ly, Element::Spark);
                            }
                            lx += (self.rand_range(3) as i32) - 1;
                            ly += 1;
                        } else {
                            let bi = self.idx(lx as usize, ly as usize);
                            if below.conducts_electricity() {
                                self.cells[bi].charge = 16;
                            } else if below.is_explosive() {
                                self.cells[bi].life = 1;
                            } else if below == Element::Wood || below == Element::Plant || below == Element::Fuse {
                                self.cells[bi].life = 14;
                            }
                            break;
                        }
                    }
                    self.cells[i].charge = 0;
                }
                if self.rand_range(1000) < 10 {
                    if self.in_bounds(x, y + 1) && self.get(x, y + 1) == Element::Empty {
                        self.set_cell(x, y + 1, Element::Water);
                    }
                }
                // Gentle wind drift
                if self.rand_range(100) < 14 {
                    let dir = if (self.frame_counter / 180) & 1 == 0 { 1 } else { -1 };
                    let nx = x + dir;
                    if self.in_bounds(nx, y) && self.get(nx, y) == Element::Empty {
                        self.swap(x, y, nx, y);
                    }
                }
                return;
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
                                Element::Gunpowder | Element::Nitro | Element::C4 | Element::Tnt => {
                                    self.cells[ni].life = 1;
                                }
                                Element::Firework if self.cells[ni].life == 0 => {
                                    self.cells[ni].life = 28 + (self.rand_range(22) as u8);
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
                            _ if ne.molten_form().is_some() && self.rand_range(100) < 18 => {
                                if let Some((me, _)) = ne.molten_form() {
                                    self.set_cell(nx, ny, me);
                                }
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
                    self.temp[i] = self.temp[i].max(820.0);
                    // Strongly radiate heat to neighbors and upward into cookware
                    for (dx, dy, target_t) in [(0, -1, 560.0), (1, 0, 440.0), (-1, 0, 440.0), (0, 1, 360.0)] {
                        let nx = x + dx;
                        let ny = y + dy;
                        if self.in_bounds(nx, ny) {
                            let ni = self.idx(nx as usize, ny as usize);
                            self.temp[ni] = self.temp[ni].max(target_t);
                        }
                    }
                    if self.in_bounds(x, y - 2) && self.get(x, y - 1) == Element::Empty {
                        let ni2 = self.idx(x as usize, (y - 2) as usize);
                        self.temp[ni2] = self.temp[ni2].max(420.0);
                    }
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
                    if self.rand_range(100) < 25 {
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
                // Boil into steam when hot! Chance scales with superheat above 100°C
                if t >= 98.0 {
                    let boil_chance = if t > 180.0 {
                        65
                    } else if t > 130.0 {
                        35
                    } else {
                        14
                    };
                    if self.rand_range(100) < boil_chance {
                        let steam_temp = t.clamp(112.0, 145.0);
                        self.set_cell(x, y, Element::Steam);
                        self.temp[i] = steam_temp;
                        // Evaporative cooling on neighboring water keeps vigorous boiling lively
                        if self.in_bounds(x, y - 1) && self.get(x, y - 1) == Element::Water {
                            let ai = self.idx(x as usize, (y - 1) as usize);
                            self.temp[ai] = (self.temp[ai] + 10.0).min(220.0);
                        }
                        return;
                    }
                }
                // Thermal convection: warm water rises past cooler water above it!
                if t > 38.0 && self.in_bounds(x, y - 1) && self.get(x, y - 1) == Element::Water {
                    let ai = self.idx(x as usize, (y - 1) as usize);
                    if t > self.temp[ai] + 8.0 && self.rand_range(100) < 48 {
                        self.swap(x, y, x, y - 1);
                        return;
                    }
                }
                // Extinguish fire / cool lava / cool molten metal
                if let Some((fx, fy)) = self.find_neighbor(x, y, Element::Fire) {
                    self.set_cell(fx, fy, Element::Steam);
                    self.set_cell(x, y, Element::Steam);
                    self.temp[i] = 115.0;
                    return;
                }
                if let Some((lx, ly)) = self.find_neighbor(x, y, Element::Lava) {
                    self.set_cell(lx, ly, Element::Stone);
                    self.set_cell(x, y, Element::Steam);
                    self.temp[i] = 135.0;
                    return;
                }
                if let Some((mx, my)) = self.find_neighbor(x, y, Element::MoltenMetal) {
                    self.set_cell(mx, my, Element::Metal);
                    self.set_cell(x, y, Element::Steam);
                    self.temp[i] = 135.0;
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
            Element::MoltenMetal => {}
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
                self.temp[i] = self.temp[i].max(680.0);
                // Heat up neighbors strongly — especially upward into kettle/pot bottoms!
                for (dx, dy, target_t) in [(0, -1, 580.0), (1, 0, 440.0), (-1, 0, 440.0), (0, 1, 360.0)] {
                    let nx = x + dx;
                    let ny = y + dy;
                    if self.in_bounds(nx, ny) {
                        let ni = self.idx(nx as usize, ny as usize);
                        self.temp[ni] = self.temp[ni].max(target_t);
                    }
                }
                // Flame convection heats solids/liquids up to 2px above through air
                if self.in_bounds(x, y - 2) && self.get(x, y - 1) == Element::Empty {
                    let ni2 = self.idx(x as usize, (y - 2) as usize);
                    self.temp[ni2] = self.temp[ni2].max(430.0);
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
                } else if self.in_bounds(x + dx, y) && self.get(x + dx, y) == Element::Empty {
                    // Lick sideways under lids/bottoms of kettles!
                    self.swap(x, y, x + dx, y);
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
                    } else if ne == Element::Firework && self.cells[ni].life == 0 {
                        self.cells[ni].life = 28 + (self.rand_range(20) as u8);
                    } else if ne == Element::Cloud {
                        self.cells[ni].charge = 16;
                    } else if ne == Element::Napalm && self.cells[ni].life == 0 {
                        self.cells[ni].life = 190;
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
                let is_steam = elem == Element::Steam;
                // Condense cool steam back into water droplets (e.g. on cool glass/lid or cold air!)
                if is_steam && (self.has_neighbor(x, y, Element::Ice) || self.has_neighbor(x, y, Element::Ln2)) && self.rand_range(100) < 40 {
                    self.set_cell(x, y, Element::Water);
                    self.temp[i] = 32.0;
                    return;
                }
                if cell.life <= 1 {
                    if is_steam && (y < 18 || t < 72.0) && self.rand_range(100) < 42 {
                        self.set_cell(x, y, Element::Water);
                        self.temp[i] = t.min(60.0);
                    } else {
                        self.set_cell(x, y, Element::Empty);
                    }
                    return;
                }
                // Gentle condensation on cold solid ceilings (distillation / kettle spout condenser!)
                if is_steam && cell.life < 120 && t < 68.0 && self.rand_range(100) < 12 {
                    self.set_cell(x, y, Element::Water);
                    self.temp[i] = t.min(55.0);
                    return;
                }
                // Age slower while still hot or submerged so boiling bubbles survive to the surface!
                let submerged = self.in_bounds(x, y - 1) && self.get(x, y - 1).is_liquid();
                let decay_chance = if is_steam && (submerged || t > 90.0) { 12 } else { 42 };
                if self.rand_range(100) < decay_chance {
                    self.cells[i].life = cell.life - 1;
                }

                let dx = (self.rand_range(3) as i32) - 1;
                let ny = y - 1;
                let bubble_chance = if is_steam { 65 } else { 30 };

                // 1. Rise upward into Empty space (or bubble UP through liquids!)
                for tx in [x + dx, x, x - dx] {
                    if !self.in_bounds(tx, ny) {
                        continue;
                    }
                    let above = self.get(tx, ny);
                    if above == Element::Empty {
                        self.swap(x, y, tx, ny);
                        return;
                    }
                    if above.is_liquid() && self.rand_range(100) < bubble_chance {
                        self.swap(x, y, tx, ny);
                        return;
                    }
                }

                // 2. Blocked above (e.g. under a kettle lid) — spread horizontally to escape out a spout!
                let spread = if is_steam { 4 } else { 3 };
                let d1 = if self.rand_range(2) == 0 { -1 } else { 1 };
                for dir in [d1, -d1] {
                    for dist in 1..=spread {
                        let nx = x + dir * dist;
                        if !self.in_bounds(nx, y) {
                            break;
                        }
                        let side = self.get(nx, y);
                        if side == Element::Empty {
                            self.swap(x, y, nx, y);
                            return;
                        }
                        if side.is_liquid() && dist == 1 && self.rand_range(100) < 30 {
                            self.swap(x, y, nx, y);
                            return;
                        }
                        if side.is_solid() {
                            break;
                        }
                    }
                }
                return;
            }
            _ => {}
        }
        }

        // 3. Movement physics (Powders & Liquids)
        if self.gravity_dir == 0 {
            return;
        }

        let gy = self.gravity_dir as i32;
        let kind = elem.kind();
        let my_density = elem.density();

        match kind {
            ElementKind::Powder => {
                let below = self.get(x, y + gy);
                if self.can_displace(below, my_density) {
                    self.swap(x, y, x, y + gy);
                    return;
                }
                let d1 = if self.rand_range(2) == 0 { -1 } else { 1 };
                let d2 = -d1;
                let b1 = self.get(x + d1, y + gy);
                if (self.border_mode == 2 || self.in_bounds(x + d1, y + gy)) && self.can_displace(b1, my_density) {
                    self.swap(x, y, x + d1, y + gy);
                } else {
                    let b2 = self.get(x + d2, y + gy);
                    if (self.border_mode == 2 || self.in_bounds(x + d2, y + gy)) && self.can_displace(b2, my_density) {
                        self.swap(x, y, x + d2, y + gy);
                    }
                }
            }
            ElementKind::Liquid => {
                // Lava, molten metals & Napalm flow slower/more viscously
                if (elem == Element::Lava || elem.is_molten_metal() || elem == Element::Napalm) && self.rand_range(100) < 42 {
                    return;
                }
                let below = self.get(x, y + gy);
                if self.can_displace(below, my_density) {
                    self.swap(x, y, x, y + gy);
                    return;
                }
                let d1 = if self.rand_range(2) == 0 { -1 } else { 1 };
                let d2 = -d1;
                let b1 = self.get(x + d1, y + gy);
                if (self.border_mode == 2 || self.in_bounds(x + d1, y + gy)) && self.can_displace(b1, my_density) {
                    self.swap(x, y, x + d1, y + gy);
                    return;
                }
                let b2 = self.get(x + d2, y + gy);
                if (self.border_mode == 2 || self.in_bounds(x + d2, y + gy)) && self.can_displace(b2, my_density) {
                    self.swap(x, y, x + d2, y + gy);
                    return;
                }
                // Horizontal dispersion
                let spread = if elem == Element::Napalm {
                    1
                } else if elem == Element::Lava || elem.is_molten_metal() {
                    2
                } else if matches!(elem, Element::Oil | Element::Mercury) {
                    3
                } else {
                    5
                };
                for dir in [d1, d2] {
                    for dist in 1..=spread {
                        let nx = x + dir * dist;
                        if self.border_mode != 2 && !self.in_bounds(nx, y) {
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
                    Element::Electrum => 0.86,
                    Element::Copper => 0.82,
                    Element::Gold => 0.78,
                    Element::Metal | Element::Brass | Element::Bronze | Element::Mercury => 0.68,
                    Element::Steel | Element::Tin | Element::Zinc => 0.60,
                    _ if elem.is_molten_metal() => 0.64,
                    Element::Water | Element::SaltWater => 0.38,
                    Element::Lava => 0.32,
                    Element::Glass => 0.24,
                    Element::Steam | Element::Fire | Element::Ln2 => 0.22,
                    Element::Stone | Element::Ice => 0.18,
                    _ => 0.14,
                };
                // Upward thermal bias in air/gases lets heat rise from flames into a kettle bottom
                let (w_side, w_up, w_down) = match elem {
                    Element::Empty | Element::Fire | Element::Smoke | Element::Steam => (0.23, 0.16, 0.38),
                    _ => (0.25, 0.25, 0.25),
                };
                let avg = self.temp_scratch[i - 1] * w_side
                    + self.temp_scratch[i + 1] * w_side
                    + self.temp_scratch[i - w] * w_up
                    + self.temp_scratch[i + w] * w_down;
                let cur = self.temp_scratch[i];
                let mut next = cur + (avg - cur) * conduct;
                // Realistic low ambient cooling inside solids/liquids so metal kettles hold heat!
                let relax = match elem {
                    Element::Lava | Element::Ln2 => 0.0,
                    Element::Ice => 0.0004,
                    Element::Empty => 0.010,
                    Element::Smoke | Element::Steam => 0.004,
                    _ if elem.is_molten_metal() => 0.0028,
                    _ => 0.0012,
                };
                if relax > 0.0 {
                    next += (self.ambient_temp - next) * relax;
                }
                self.temp[i] = next.clamp(-200.0, 2400.0);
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
                    let fade = (cell.life as f32 / 150.0).clamp(0.42, 1.0);
                    r = (232.0 * fade + 32.0 * (1.0 - fade)) as i32;
                    g = (242.0 * fade + 36.0 * (1.0 - fade)) as i32;
                    b = (252.0 * fade + 48.0 * (1.0 - fade)) as i32;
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
                Element::MoltenMetal
                | Element::MoltenCopper
                | Element::MoltenTin
                | Element::MoltenZinc
                | Element::MoltenGold
                | Element::MoltenBronze
                | Element::MoltenBrass
                | Element::MoltenSteel
                | Element::MoltenElectrum => {
                    let pulse = (((i as u32).wrapping_add(fc * 2)) & 15) as i32;
                    r += pulse * 2;
                    g += pulse * 3;
                    b += pulse;
                }
                Element::Copper | Element::Gold | Element::Brass | Element::Bronze | Element::Electrum => {
                    // Subtle metallic specular sheen!
                    let sheen = (((i as u32).wrapping_add(i as u32 / w as u32)) & 15) as i32;
                    if sheen == 0 {
                        r += 24;
                        g += 22;
                        b += 18;
                    }
                }
                Element::Switch => {
                    let is_on = (cell.variant & 1) == 1;
                    if is_on {
                        r = 46;
                        g = 236;
                        b = 118;
                    } else {
                        r = 172;
                        g = 48;
                        b = 58;
                    }
                }
                Element::Lamp => {
                    if self.logic_state[i] == 1 || cell.charge > 6 {
                        r = 255;
                        g = 242;
                        b = 138;
                    }
                }
                Element::NodeAnd
                | Element::NodeOr
                | Element::NodeNot
                | Element::NodeXor
                | Element::NodeDiode
                | Element::NodeLatch => {
                    let active = if elem == Element::NodeDiode {
                        self.logic_state[i] == 1
                    } else {
                        self.gate_out[i] == 1
                    };
                    if active {
                        r += 68;
                        g += 72;
                        b += 58;
                    }
                    // Highlight output edge pixel along gate's direction so arrow direction is unmistakable!
                    let (ox, oy) = Self::dir_vec(cell.variant);
                    let x = (i % w) as i32;
                    let y = (i / w) as i32;
                    if self.in_bounds(x + ox, y + oy) && self.cells[self.idx((x + ox) as usize, (y + oy) as usize)].elem != elem {
                        r = if active { 255 } else { 230 };
                        g = if active { 252 } else { 220 };
                        b = if active { 170 } else { 110 };
                    }
                }
                Element::Wire => {
                    if self.logic_state[i] == 1 {
                        r = 78;
                        g = 240;
                        b = 255;
                    }
                }
                Element::Acid => {
                    let shimmer = (((i as u32).wrapping_add(fc * 5)) & 15) as i32;
                    g = (g + shimmer).min(255);
                }
                Element::Water | Element::SaltWater => {
                    if t >= 90.0 {
                        // Vigorous boiling water: bright frothy bubbles!
                        let bubble = ((i as u32).wrapping_add(fc * 7)) & 15;
                        if bubble < 4 {
                            r = 215;
                            g = 236;
                            b = 252;
                        } else {
                            r += 34;
                            g += 46;
                            b += 28;
                        }
                    } else if t > 60.0 {
                        // Simmering warm water: subtle cyan-white agitation
                        let heat_f = ((t - 60.0) / 30.0).clamp(0.0, 1.0);
                        let shimmer = (((i as u32).wrapping_add(fc * 3)) & 31) as i32;
                        r += (heat_f * 24.0) as i32;
                        g += (heat_f * 30.0) as i32;
                        if shimmer < 3 {
                            r += 26;
                            g += 32;
                            b += 24;
                        }
                    } else {
                        let shimmer = (((i as u32).wrapping_add(fc)) & 31) as i32;
                        if shimmer < 2 {
                            r += 24;
                            g += 28;
                            b += 26;
                        }
                    }
                }
                Element::Ln2 => {
                    let shimmer = (((i as u32).wrapping_add(fc * 3)) & 15) as i32;
                    if shimmer < 3 {
                        r = 205;
                        g = 248;
                        b = 255;
                    }
                }
                Element::Mercury => {
                    // Gleaming liquid metal reflections!
                    let sheen = (((i as u32).wrapping_add(fc * 2)) & 31) as i32;
                    if sheen < 4 {
                        r += 48;
                        g += 50;
                        b += 54;
                    } else if sheen > 28 {
                        r -= 28;
                        g -= 26;
                        b -= 22;
                    }
                }
                Element::Battery => {
                    let pulse = (((fc / 4).wrapping_add(i as u32 / 7)) & 3) as i32;
                    if pulse == 0 {
                        r = 175;
                        g = 148;
                        b = 255;
                    }
                }
                Element::Tnt => {
                    // Subtle striped TNT texture band!
                    let y = i / w;
                    if y % 6 == 2 || y % 6 == 3 {
                        r = 242;
                        g = 236;
                        b = 224;
                    }
                }
                Element::Cloud => {
                    if cell.charge > 6 {
                        r = 255;
                        g = 250;
                        b = 185;
                    }
                }
                Element::Firework => {
                    if cell.life > 0 {
                        r = 255;
                        g = 245;
                        b = 160;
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
                Element::Fuse | Element::Thermite | Element::Coal | Element::Wood | Element::Plant | Element::Oil | Element::Napalm => {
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

            // Thermal incandescence on hot metals/stone/sand/glass (visible warm glow starting ~220°C)
            if t > 220.0
                && (elem.molten_form().is_some()
                    || matches!(elem, Element::Stone | Element::Sand | Element::Glass))
            {
                let heat = ((t - 220.0) / 1150.0).clamp(0.0, 1.0);
                r += (heat * 190.0) as i32;
                g += (heat * heat * 105.0) as i32;
                b -= (heat * 65.0) as i32;
            }

            // DC Logic Signal highlight on metal/liquid conductors!
            if self.logic_state[i] == 1 && elem != Element::Wire && elem != Element::Switch && elem != Element::Lamp && elem.is_logic_conductor() {
                r = (r + 30).min(255);
                g = (g + 95).min(255);
                b = (b + 125).min(255);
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

        // Soft additive ambient light halo around bright elements (Fire, Lava, MoltenMetal, Spark, Ln2)
        if !heat_view {
            for y in 1..h - 1 {
                let row = y * w;
                for x in 1..w - 1 {
                    let i = row + x;
                    let elem = self.cells[i].elem;
                    let (gr, gg, gb): (u8, u8, u8) = match elem {
                        Element::Fire => (24, 11, 2),
                        Element::Lava => (28, 10, 2),
                        _ if elem.is_molten_metal() => (24, 14, 3),
                        Element::Lamp if self.logic_state[i] == 1 || self.cells[i].charge > 6 => (38, 34, 14),
                        Element::Switch if (self.cells[i].variant & 1) == 1 => (4, 20, 8),
                        Element::Wire if self.logic_state[i] == 1 => (4, 18, 22),
                        Element::Spark => (26, 24, 12),
                        Element::Acid => (4, 16, 4),
                        Element::Ln2 => (2, 12, 20),
                        _ => continue,
                    };
                    for ni in [i - 1, i + 1, i - w, i + w] {
                        if self.cells[ni].elem == Element::Empty {
                            let no = ni * 4;
                            self.rgba[no] = self.rgba[no].saturating_add(gr);
                            self.rgba[no + 1] = self.rgba[no + 1].saturating_add(gg);
                            self.rgba[no + 2] = self.rgba[no + 2].saturating_add(gb);
                        }
                    }
                }
            }
        }

        // Overlay flying explosion debris, colored firework sparks & tracers
        for d in &self.debris {
            let x = d.x.round() as i32;
            let y = d.y.round() as i32;
            if self.in_bounds(x, y) {
                let o = self.idx(x as usize, y as usize) * 4;
                self.rgba[o] = d.color[0];
                self.rgba[o + 1] = d.color[1];
                self.rgba[o + 2] = d.color[2];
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
        let f = ((-t) / 196.0).clamp(0.0, 1.0);
        ((24.0 * (1.0 - f)) as u8, (140.0 + 105.0 * f) as u8, 255)
    } else if t < 100.0 {
        let f = (t / 100.0).clamp(0.0, 1.0);
        ((20.0 + f * 180.0) as u8, (50.0 + f * 175.0) as u8, (180.0 - f * 145.0) as u8)
    } else if t < 400.0 {
        let f = ((t - 100.0) / 300.0).clamp(0.0, 1.0);
        ((200.0 + f * 55.0) as u8, (225.0 - f * 125.0) as u8, (35.0 - f * 30.0) as u8)
    } else {
        let f = ((t - 400.0) / 1100.0).clamp(0.0, 1.0);
        (255, (100.0 + f * 155.0) as u8, (f * 235.0) as u8)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets;

    #[test]
    fn metal_kettle_boils_water_over_fire() {
        let mut w = World::new(120, 90);
        // Build a 4px-thick metal kettle filled with water
        for x in 40..=80 {
            for y in 45..=48 {
                w.set_cell(x, y, Element::Metal);
            }
        }
        for y in 26..=44 {
            w.set_cell(40, y, Element::Metal);
            w.set_cell(41, y, Element::Metal);
            w.set_cell(79, y, Element::Metal);
            w.set_cell(80, y, Element::Metal);
        }
        for y in 34..=44 {
            for x in 42..=78 {
                w.set_cell(x, y, Element::Water);
            }
        }
        // Place burning coal right beneath the metal bottom (1px air gap too!)
        for x in 44..=76 {
            w.set_cell(x, 51, Element::Coal);
            w.set_cell(x, 52, Element::Coal);
        }
        w.ignite(60, 51, 18);

        let mut ever_had_steam = false;
        let mut max_water_temp = 0.0f32;
        for _ in 0..320 {
            // Keep fire alive under the kettle just like a stove
            for x in (46..=74).step_by(4) {
                if w.get(x, 50) == Element::Empty {
                    w.set_cell(x, 50, Element::Fire);
                }
            }
            w.step();
            for i in 0..w.cells.len() {
                let e = w.cells[i].elem;
                if e == Element::Steam {
                    ever_had_steam = true;
                }
                if e == Element::Water && w.temp[i] > max_water_temp {
                    max_water_temp = w.temp[i];
                }
            }
        }
        assert!(
            max_water_temp >= 98.0,
            "Water inside metal kettle should reach boiling temp, got {max_water_temp}"
        );
        assert!(ever_had_steam, "Water inside metal kettle should boil into Steam");
    }

    #[test]
    fn steam_bubbles_up_through_water() {
        let mut w = World::new(60, 60);
        // Box holding a tall column of water
        for x in 20..=40 {
            w.set_cell(x, 45, Element::Metal);
        }
        for y in 15..=45 {
            w.set_cell(20, y, Element::Metal);
            w.set_cell(40, y, Element::Metal);
        }
        for y in 20..=44 {
            for x in 21..=39 {
                w.set_cell(x, y, Element::Water);
            }
        }
        // Inject steam bubbles at the bottom of the water
        for x in 27..=33 {
            w.set_cell(x, 43, Element::Steam);
            let i = w.idx(x as usize, 43);
            w.temp[i] = 120.0;
        }
        for _ in 0..60 {
            w.step();
        }
        // At least one steam bubble should have risen above y = 30
        let risen = (0..30).any(|y| (21..=39).any(|x| w.get(x, y) == Element::Steam));
        assert!(risen, "Steam should bubble upward through water");
    }

    #[test]
    fn kettle_preset_produces_steam_and_stays_bounded() {
        let mut w = World::new(320, 180);
        presets::load_preset(&mut w, "kettle");
        let mut steam_count = 0usize;
        for _ in 0..160 {
            w.step();
            steam_count = steam_count.max(
                w.cells.iter().filter(|c| c.elem == Element::Steam).count(),
            );
        }
        assert!(steam_count > 10, "Kettle preset should actively produce steam, got {steam_count}");
        assert!(
            w.temp.iter().all(|t| t.is_finite() && *t >= -200.0 && *t <= 2400.0),
            "Temperatures must remain finite and clamped"
        );
    }

    #[test]
    fn cold_steam_condenses_near_ice() {
        let mut w = World::new(40, 40);
        for x in 15..=25 {
            w.set_cell(x, 15, Element::Ice);
        }
        for x in 17..=23 {
            w.set_cell(x, 16, Element::Steam);
        }
        for _ in 0..40 {
            w.step();
        }
        let water_near_ice = (16..=39).any(|y| (10..=30).any(|x| w.get(x, y) == Element::Water));
        assert!(water_near_ice, "Steam touching ice should condense into water");
    }

    #[test]
    fn heat_diffusion_weights_conserve_uniform_temperature() {
        let mut w = World::new(20, 20);
        for y in 0..20 {
            for x in 0..20 {
                w.set_cell(x, y, Element::Metal);
                let i = w.idx(x as usize, y as usize);
                w.temp[i] = 200.0;
            }
        }
        w.diffuse_heat();
        let center_temp = w.get_temp(10, 10);
        // Should only relax gently toward ambient (0.0012 * (22 - 200) = -0.2136°C), NOT drop by 4%!
        assert!(
            center_temp > 199.0 && center_temp < 200.1,
            "Uniform metal block should conserve heat, got {center_temp}"
        );
    }

    #[test]
    fn undo_and_redo_restore_world_state() {
        let mut w = World::new(40, 40);
        w.set_cell(10, 10, Element::Stone);
        w.push_undo();
        w.set_cell(10, 10, Element::C4);
        assert_eq!(w.get(10, 10), Element::C4);
        assert!(w.undo());
        assert_eq!(w.get(10, 10), Element::Stone);
        assert!(w.redo());
        assert_eq!(w.get(10, 10), Element::C4);
    }

    #[test]
    fn flood_fill_fills_enclosed_kettle_only() {
        let mut w = World::new(40, 40);
        w.draw_rect(10, 10, 25, 25, 2, false, Element::Metal, true);
        let filled = w.flood_fill(18, 18, Element::Water);
        assert!(filled > 50, "Expected enclosed box to flood fill, filled={filled}");
        assert_eq!(w.get(18, 18), Element::Water);
        assert_eq!(w.get(2, 2), Element::Empty, "Flood fill must not leak outside");
    }

    #[test]
    fn liquid_nitrogen_freezes_water_into_ice() {
        let mut w = World::new(40, 40);
        w.draw_rect(8, 25, 32, 35, 2, false, Element::Glass, true);
        for x in 10..=30 {
            for y in 27..=33 {
                w.set_cell(x, y, Element::Water);
            }
            for y in 22..=25 {
                w.set_cell(x, y, Element::Ln2);
            }
        }
        for _ in 0..40 {
            w.step();
        }
        let ice_count = w.cells.iter().filter(|c| c.elem == Element::Ice).count();
        assert!(ice_count > 5, "Liquid nitrogen should freeze water into Ice, got {ice_count}");
    }

    #[test]
    fn salt_water_boils_leaving_salt_residue() {
        let mut w = World::new(40, 40);
        for x in 12..=28 {
            w.set_cell(x, 28, Element::Metal);
            let i = w.idx(x as usize, 28);
            w.temp[i] = 450.0;
            w.set_cell(x, 27, Element::SaltWater);
            let wi = w.idx(x as usize, 27);
            w.temp[wi] = 160.0;
        }
        let mut ever_had_salt = false;
        for _ in 0..50 {
            w.step();
            if w.cells.iter().any(|c| c.elem == Element::Salt) {
                ever_had_salt = true;
                break;
            }
        }
        assert!(ever_had_salt, "Boiling SaltWater should leave Salt residue behind");
    }

    #[test]
    fn battery_powers_adjacent_metal_wire() {
        let mut w = World::new(40, 40);
        w.set_cell(10, 20, Element::Battery);
        for x in 11..=22 {
            w.set_cell(x, 20, Element::Metal);
        }
        let mut charged = false;
        for _ in 0..40 {
            w.step();
            if (11..=22).any(|x| w.cells[w.idx(x, 20)].charge > 0) {
                charged = true;
                break;
            }
        }
        assert!(charged, "Battery should inject electrical charge into adjacent Metal wire");
    }

    #[test]
    fn mercury_sinks_below_water_and_sand() {
        let mut w = World::new(30, 40);
        w.draw_rect(8, 30, 22, 36, 2, true, Element::Stone, true);
        for x in 10..=20 {
            w.set_cell(x, 24, Element::Water);
            w.set_cell(x, 25, Element::Water);
            w.set_cell(x, 26, Element::Water);
            w.set_cell(x, 20, Element::Mercury);
        }
        for _ in 0..50 {
            w.step();
        }
        let max_mercury_y = (0..40)
            .filter(|&y| (0..30).any(|x| w.get(x, y) == Element::Mercury))
            .max()
            .unwrap_or(0);
        let min_water_y = (0..40)
            .filter(|&y| (0..30).any(|x| w.get(x, y) == Element::Water))
            .min()
            .unwrap_or(40);
        assert!(max_mercury_y > min_water_y, "Mercury must sink below Water");
    }

    #[test]
    fn firework_launches_and_bursts_into_sparks() {
        let mut w = World::new(80, 80);
        w.set_cell(40, 65, Element::Firework);
        w.ignite(40, 65, 2);
        let mut saw_burst = false;
        for _ in 0..90 {
            w.step();
            if w.debris.len() >= 10 && !w.flashes.is_empty() {
                saw_burst = true;
                break;
            }
        }
        assert!(saw_burst, "Ignited Firework should launch and burst into sparks + flash");
    }

    #[test]
    fn alloy_smelting_and_solidification() {
        let mut w = World::new(64, 48);
        // Bronze: MoltenCopper + MoltenTin -> MoltenBronze
        w.set_cell(20, 20, Element::Stone);
        w.set_cell(21, 20, Element::Stone);
        w.set_cell(20, 19, Element::MoltenCopper);
        w.set_cell(21, 19, Element::MoltenTin);
        for _ in 0..8 {
            w.step();
        }
        assert!(
            w.cells.iter().any(|c| matches!(c.elem, Element::MoltenBronze | Element::Bronze)),
            "MoltenCopper + MoltenTin should smelt into Bronze"
        );

        // Brass: MoltenCopper + MoltenZinc -> MoltenBrass
        w.clear();
        w.set_cell(20, 20, Element::Stone);
        w.set_cell(21, 20, Element::Stone);
        w.set_cell(20, 19, Element::MoltenCopper);
        w.set_cell(21, 19, Element::MoltenZinc);
        for _ in 0..8 {
            w.step();
        }
        assert!(
            w.cells.iter().any(|c| matches!(c.elem, Element::MoltenBrass | Element::Brass)),
            "MoltenCopper + MoltenZinc should smelt into Brass"
        );

        // Steel: MoltenMetal + Coal -> MoltenSteel
        w.clear();
        w.set_cell(20, 20, Element::Stone);
        w.set_cell(21, 20, Element::Stone);
        w.set_cell(20, 19, Element::MoltenMetal);
        w.set_cell(21, 19, Element::Coal);
        for _ in 0..8 {
            w.step();
        }
        assert!(
            w.cells.iter().any(|c| matches!(c.elem, Element::MoltenSteel | Element::Steel)),
            "MoltenMetal + Coal should smelt into Steel"
        );

        // Electrum: MoltenGold + MoltenCopper -> MoltenElectrum
        w.clear();
        w.set_cell(20, 20, Element::Stone);
        w.set_cell(21, 20, Element::Stone);
        w.set_cell(20, 19, Element::MoltenGold);
        w.set_cell(21, 19, Element::MoltenCopper);
        for _ in 0..8 {
            w.step();
        }
        assert!(
            w.cells.iter().any(|c| matches!(c.elem, Element::MoltenElectrum | Element::Electrum)),
            "MoltenGold + MoltenCopper should smelt into Electrum"
        );
    }

    #[test]
    fn logic_gates_and_or_not_xor_latch() {
        let mut w = World::new(80, 40);
        // Switch A + Switch B -> AND (dir Right) -> Wire -> Lamp
        for x in 10..=12 { w.set_cell(x, 10, Element::Switch); }
        for x in 10..=12 { w.set_cell(x, 16, Element::Switch); }
        for x in 13..=19 { w.set_cell(x, 10, Element::Wire); }
        for x in 13..=19 { w.set_cell(x, 16, Element::Wire); }
        for y in 10..=16 { w.set_cell_with_dir(20, y, Element::NodeAnd, 0); }
        for x in 21..=26 { w.set_cell(x, 13, Element::Wire); }
        w.set_cell(27, 13, Element::Lamp);

        assert!(w.toggle_switch_at(11, 10)); // A=1, B=0
        for _ in 0..10 { w.step(); }
        assert_eq!(w.logic_state[w.idx(27, 13)], 0, "AND should be 0 when only one input is ON");

        assert!(w.toggle_switch_at(11, 16)); // A=1, B=1
        for _ in 0..10 { w.step(); }
        assert_eq!(w.logic_state[w.idx(27, 13)], 1, "AND should be 1 when both inputs are ON");

        // NOT gate inversion
        w.clear();
        w.set_cell(10, 10, Element::Switch);
        for x in 11..=15 { w.set_cell(x, 10, Element::Wire); }
        w.set_cell_with_dir(16, 10, Element::NodeNot, 0);
        for x in 17..=22 { w.set_cell(x, 10, Element::Wire); }
        w.set_cell(23, 10, Element::Lamp);
        for _ in 0..8 { w.step(); }
        assert_eq!(w.logic_state[w.idx(23, 10)], 1, "NOT should output 1 when input is OFF");
        w.toggle_switch_at(10, 10);
        for _ in 0..8 { w.step(); }
        assert_eq!(w.logic_state[w.idx(23, 10)], 0, "NOT should output 0 when input is ON");

        // XOR gate
        w.clear();
        for x in 10..=12 { w.set_cell(x, 10, Element::Switch); }
        for x in 10..=12 { w.set_cell(x, 16, Element::Switch); }
        for x in 13..=19 { w.set_cell(x, 10, Element::Wire); }
        for x in 13..=19 { w.set_cell(x, 16, Element::Wire); }
        for y in 10..=16 { w.set_cell_with_dir(20, y, Element::NodeXor, 0); }
        for x in 21..=26 { w.set_cell(x, 13, Element::Wire); }
        w.set_cell(27, 13, Element::Lamp);
        w.toggle_switch_at(11, 10);
        for _ in 0..10 { w.step(); }
        assert_eq!(w.logic_state[w.idx(27, 13)], 1, "XOR(1,0) must be 1");
        w.toggle_switch_at(11, 16);
        for _ in 0..10 { w.step(); }
        assert_eq!(w.logic_state[w.idx(27, 13)], 0, "XOR(1,1) must be 0");

        // T-Latch toggle on rising edge
        w.clear();
        w.set_cell(10, 10, Element::Switch);
        for x in 11..=14 { w.set_cell(x, 10, Element::Wire); }
        w.set_cell_with_dir(15, 10, Element::NodeLatch, 0);
        for x in 16..=20 { w.set_cell(x, 10, Element::Wire); }
        w.set_cell(21, 10, Element::Lamp);
        w.toggle_switch_at(10, 10); // rising edge #1 -> ON
        for _ in 0..8 { w.step(); }
        assert_eq!(w.logic_state[w.idx(21, 10)], 1, "Latch should turn ON on first pulse");
        w.toggle_switch_at(10, 10); // release -> stays ON
        for _ in 0..8 { w.step(); }
        assert_eq!(w.logic_state[w.idx(21, 10)], 1, "Latch must hold state after pulse drops");
        w.toggle_switch_at(10, 10); // rising edge #2 -> OFF
        for _ in 0..8 { w.step(); }
        assert_eq!(w.logic_state[w.idx(21, 10)], 0, "Latch should toggle OFF on second pulse");
    }

    #[test]
    fn custom_map_serialization_and_modes() {
        let mut w = World::new(120, 80);
        w.set_border_mode(2);
        w.set_gravity_dir(-1);
        w.set_ambient_temp(-35.0);
        w.generate_map("caves", 12345);
        let data = w.serialize_map();
        let mut w2 = World::new(64, 64);
        assert!(w2.deserialize_map(&data));
        assert_eq!(w2.width, 120);
        assert_eq!(w2.height, 80);
        assert_eq!(w2.border_mode, 2);
        assert_eq!(w2.gravity_dir, -1);
        assert!((w2.ambient_temp - (-35.0)).abs() < 0.01);
        // Verify inverted gravity pushes sand upward!
        w2.clear();
        w2.set_cell(60, 40, Element::Sand);
        for _ in 0..10 {
            w2.step();
        }
        assert!(
            (0..38).any(|y| w2.get(60, y) == Element::Sand),
            "Sand should fall upward when gravity_dir == -1"
        );
    }

    #[test]
    fn all_presets_load_and_step_safely() {
        for name in ["bunker", "lab", "volcano", "circuit", "kettle", "fireworks", "weather", "cryo", "foundry", "logic"] {
            let mut w = World::new(320, 180);
            presets::load_preset(&mut w, name);
            for _ in 0..60 {
                w.step();
            }
            assert!(
                w.temp.iter().all(|t| t.is_finite() && *t >= -200.0 && *t <= 2400.0),
                "Preset {name} produced invalid temperature"
            );
            w.render(false);
            w.render(true);
        }
    }
}
