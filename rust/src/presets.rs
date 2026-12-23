use crate::elements::Element;
use crate::world::World;

fn fill_rect(w: &mut World, x0: i32, y0: i32, x1: i32, y1: i32, elem: Element) {
    for y in y0..=y1 {
        for x in x0..=x1 {
            w.set_cell(x, y, elem);
        }
    }
}

fn fill_circle(w: &mut World, cx: i32, cy: i32, r: i32, elem: Element) {
    let r2 = r * r;
    for dy in -r..=r {
        for dx in -r..=r {
            if dx * dx + dy * dy <= r2 {
                w.set_cell(cx + dx, cy + dy, elem);
            }
        }
    }
}

pub fn load_preset(w: &mut World, name: &str) {
    w.clear();
    let gw = w.width as i32;
    let gh = w.height as i32;

    match name {
        "kettle" => {
            // Stone ground
            fill_rect(w, 0, gh - 12, gw - 1, gh - 1, Element::Stone);

            let cx = gw / 2;
            let base_y = gh - 13;

            // Stone hearth walls holding the fire/coal under the kettle
            fill_rect(w, cx - 54, base_y - 24, cx - 44, base_y, Element::Stone);
            fill_rect(w, cx + 44, base_y - 24, cx + 54, base_y, Element::Stone);

            // Glowing coal bed + active flames beneath the kettle bottom
            fill_rect(w, cx - 40, base_y - 8, cx + 40, base_y, Element::Coal);
            w.ignite(cx, base_y - 4, 40);
            fill_rect(w, cx - 34, base_y - 18, cx + 34, base_y - 10, Element::Fire);

            // Metal kettle resting on the stone hearth!
            // Thick conductive bottom (5px) so the user immediately sees heat traveling through metal
            let kx0 = cx - 46;
            let kx1 = cx + 46;
            let ky0 = base_y - 72;
            let ky1 = base_y - 25;
            fill_rect(w, kx0, ky0, kx1, ky1, Element::Metal);
            fill_rect(w, kx0 + 5, ky0 + 4, kx1 - 5, ky1 - 5, Element::Empty);

            // Spout opening on the right side (angled upward)
            w.draw_line(kx1 - 3, ky0 + 20, kx1 + 26, ky0 + 6, 3, 1, Element::Metal, true);
            w.draw_line(kx1 - 5, ky0 + 20, kx1 + 26, ky0 + 6, 1, 1, Element::Empty, true);
            // Open mouth at the top-center of the kettle lid too
            fill_rect(w, cx - 10, ky0, cx + 10, ky0 + 5, Element::Empty);

            // Fill kettle cleanly below the spout opening so only steam shoots out!
            fill_rect(w, kx0 + 5, ky1 - 24, kx1 - 5, ky1 - 5, Element::Water);

            // Pre-warm the bottom slightly so bubbling starts fast!
            for y in (ky1 - 6)..=ky1 {
                for x in (kx0 + 8)..=(kx1 - 8) {
                    if w.in_bounds(x, y) {
                        let i = w.idx(x as usize, y as usize);
                        w.temp[i] = 240.0;
                    }
                }
            }
            for y in (ky1 - 16)..=(ky1 - 6) {
                for x in (kx0 + 8)..=(kx1 - 8) {
                    if w.in_bounds(x, y) {
                        let i = w.idx(x as usize, y as usize);
                        w.temp[i] = 88.0;
                    }
                }
            }

            // Little glass condenser shelf above the spout so steam drips back as water too!
            w.draw_line(kx1 + 12, ky0 - 30, kx1 + 52, ky0 - 20, 2, 0, Element::Glass, true);

            // Extra water bucket on the left to pour/play with
            fill_rect(w, 20, base_y - 42, 68, base_y, Element::Glass);
            fill_rect(w, 24, base_y - 42, 64, base_y - 4, Element::Empty);
            fill_rect(w, 24, base_y - 26, 64, base_y - 4, Element::Water);
            fill_rect(w, 34, base_y - 36, 54, base_y - 28, Element::Ice);
        }
        "bunker" | "bomb_house" => {
            // Solid stone ground
            fill_rect(w, 0, gh - 14, gw - 1, gh - 1, Element::Stone);
            fill_rect(w, 0, gh - 16, gw - 1, gh - 15, Element::Sand);

            // Central steel & wood bunker packed with gunpowder, C4 and nitro
            let bx = gw / 2 - 48;
            let by = gh - 72;
            fill_rect(w, bx, by, bx + 96, by + 56, Element::Metal);
            fill_rect(w, bx + 4, by + 4, bx + 92, by + 55, Element::Empty);

            // Wooden interior floor & roof supports
            fill_rect(w, bx + 4, by + 30, bx + 92, by + 33, Element::Wood);
            fill_rect(w, bx + 30, by + 4, bx + 33, by + 55, Element::Wood);
            fill_rect(w, bx + 64, by + 4, bx + 67, by + 55, Element::Wood);

            // Gunpowder mound (left chamber)
            fill_rect(w, bx + 6, by + 38, bx + 28, by + 54, Element::Gunpowder);
            // C4 charge (center chamber)
            fill_rect(w, bx + 42, by + 42, bx + 56, by + 54, Element::C4);
            // Nitro glass flask (right chamber)
            fill_rect(w, bx + 70, by + 36, bx + 90, by + 54, Element::Glass);
            fill_rect(w, bx + 72, by + 38, bx + 88, by + 52, Element::Nitro);

            // Upper floor gunpowder barrels & oil
            fill_rect(w, bx + 10, by + 16, bx + 25, by + 29, Element::Gunpowder);
            fill_rect(w, bx + 40, by + 14, bx + 58, by + 29, Element::Oil);
            fill_rect(w, bx + 72, by + 18, bx + 86, by + 29, Element::Gunpowder);

            // Long fuse running from left tower to the bunker
            w.draw_line(bx - 66, gh - 20, bx + 10, gh - 20, 1, 0, Element::Fuse, true);
            w.draw_line(bx + 10, gh - 20, bx + 10, by + 46, 1, 0, Element::Fuse, true);

            // Metal detonator wire from the right side into C4!
            w.draw_line(bx + 96, by + 48, bx + 148, by + 48, 0, 1, Element::Metal, true);
            w.draw_line(bx + 148, by + 48, bx + 148, by + 18, 0, 1, Element::Metal, true);
            // Connect wire inside to C4
            w.draw_line(bx + 56, by + 48, bx + 96, by + 48, 0, 1, Element::Metal, true);

            // A glowing thermite cup sitting on the bunker roof!
            fill_rect(w, gw / 2 - 14, by - 12, gw / 2 + 14, by - 1, Element::Stone);
            fill_rect(w, gw / 2 - 11, by - 12, gw / 2 + 11, by - 4, Element::Thermite);

            // Ignite the far-left fuse tip slightly so action starts immediately!
            w.ignite(bx - 66, gh - 20, 3);
        }
        "lab" => {
            // Stone base floor
            fill_rect(w, 0, gh - 12, gw - 1, gh - 1, Element::Stone);

            // 1. Glass Acid Beaker on the left
            fill_rect(w, 22, gh - 74, 82, gh - 13, Element::Glass);
            fill_rect(w, 26, gh - 74, 78, gh - 17, Element::Empty);
            fill_rect(w, 26, gh - 48, 78, gh - 17, Element::Acid);
            // Metal grate suspended above acid (draw acid droplets falling? Keep solid shelf)
            fill_rect(w, 34, gh - 84, 70, gh - 80, Element::Metal);
            fill_rect(w, 48, gh - 102, 56, gh - 85, Element::Rust);

            // 2. Water + Oil Pool (center-left)
            fill_rect(w, 94, gh - 56, 178, gh - 13, Element::Stone);
            fill_rect(w, 98, gh - 56, 174, gh - 17, Element::Empty);
            fill_rect(w, 98, gh - 34, 174, gh - 17, Element::Water);
            fill_rect(w, 98, gh - 46, 174, gh - 35, Element::Oil);

            // 3. Thermite cutting through stacked metal plates (center-right)
            fill_rect(w, 192, gh - 58, 248, gh - 54, Element::Metal);
            fill_rect(w, 192, gh - 44, 248, gh - 40, Element::Metal);
            fill_rect(w, 192, gh - 30, 248, gh - 26, Element::Metal);
            fill_rect(w, 192, gh - 72, 195, gh - 13, Element::Stone);
            fill_rect(w, 245, gh - 72, 248, gh - 13, Element::Stone);
            fill_rect(w, 206, gh - 74, 234, gh - 59, Element::Thermite);

            // 4. Clone Sand Fountain on far right
            fill_rect(w, 272, 28, 282, 34, Element::Clone);
            fill_circle(w, 277, 26, 2, Element::Sand);
            // Funnel to catch sand
            w.draw_line(256, gh - 68, 272, gh - 40, 2, 0, Element::Wood, true);
            w.draw_line(298, gh - 68, 282, gh - 40, 2, 0, Element::Wood, true);
            fill_rect(w, 258, gh - 24, 296, gh - 13, Element::Void);
        }
        "volcano" => {
            // Stone base
            fill_rect(w, 0, gh - 10, gw - 1, gh - 1, Element::Stone);

            // Left mountain lake
            fill_rect(w, 0, gh - 42, 92, gh - 11, Element::Stone);
            fill_rect(w, 4, gh - 42, 86, gh - 15, Element::Water);
            fill_rect(w, 0, gh - 50, 24, gh - 43, Element::Plant);

            // Center volcano cone
            let cx = gw / 2 + 12;
            for y in 42..(gh - 10) {
                let h_frac = (y - 42) as f32 / (gh - 52) as f32;
                let half_w = (16.0 + h_frac * 92.0) as i32;
                fill_rect(w, cx - half_w, y, cx + half_w, y, Element::Stone);
                // Lava throat
                let throat = (6.0 + h_frac * 18.0) as i32;
                fill_rect(w, cx - throat, y, cx + throat, y, Element::Lava);
            }
            // Clear volcano mouth so lava bubbles out
            fill_rect(w, cx - 14, 34, cx + 14, 52, Element::Empty);
            fill_circle(w, cx, 50, 11, Element::Lava);

            // Ice ledge on right slope
            fill_rect(w, cx + 36, 78, cx + 78, 86, Element::Ice);
            fill_rect(w, cx + 52, 87, cx + 110, 95, Element::Plant);
            fill_rect(w, gw - 42, gh - 34, gw - 6, gh - 11, Element::Sand);

            // Tiny gunpowder surprise buried in the flank
            fill_circle(w, cx - 32, gh - 46, 8, Element::Gunpowder);
        }
        "circuit" => {
            // Stone base
            fill_rect(w, 0, gh - 12, gw - 1, gh - 1, Element::Stone);

            // A dramatic serpentine metal wire connecting 5 explosive pods
            let ys = [gh - 42, gh - 74, gh - 106];
            // Left start pad
            w.draw_line(18, ys[0], gw - 28, ys[0], 0, 1, Element::Metal, true);
            w.draw_line(gw - 28, ys[0], gw - 28, ys[1], 0, 1, Element::Metal, true);
            w.draw_line(28, ys[1], gw - 28, ys[1], 0, 1, Element::Metal, true);
            w.draw_line(28, ys[1], 28, ys[2], 0, 1, Element::Metal, true);
            w.draw_line(28, ys[2], gw - 28, ys[2], 0, 1, Element::Metal, true);

            // Explosive nodes along the circuit
            fill_circle(w, 72, ys[0] - 8, 7, Element::Gunpowder);
            w.draw_line(72, ys[0] - 2, 72, ys[0], 0, 1, Element::Fuse, true);

            fill_circle(w, 160, ys[0] - 9, 8, Element::Nitro);
            fill_rect(w, 151, ys[0] - 18, 169, ys[0] - 1, Element::Glass);
            fill_circle(w, 160, ys[0] - 9, 7, Element::Nitro);
            w.set_cell(160, ys[0] - 1, Element::Metal);

            fill_circle(w, 240, ys[0] - 8, 7, Element::Gunpowder);
            w.set_cell(240, ys[0] - 1, Element::Fuse);

            fill_rect(w, 200, ys[1] - 12, 214, ys[1] - 1, Element::C4);
            fill_rect(w, 102, ys[1] - 12, 116, ys[1] - 1, Element::C4);

            // Top fireworks: thermite & powder row
            for i in 0..5 {
                let px = 64 + i * 48;
                fill_rect(w, px - 6, ys[2] - 12, px + 6, ys[2] - 2, Element::Metal);
                fill_rect(w, px - 4, ys[2] - 10, px + 4, ys[2] - 3, if i % 2 == 0 { Element::Gunpowder } else { Element::Thermite });
                w.set_cell(px, ys[2] - 1, Element::Fuse);
            }

            // Spark at the start of the wire!
            w.ignite(20, ys[0], 2);
        }
        "fireworks" => {
            // Stone ground
            fill_rect(w, 0, gh - 10, gw - 1, gh - 1, Element::Stone);

            // Row of firework mortar tubes launched by a Battery & staggered fuses!
            fill_rect(w, 24, gh - 18, 30, gh - 11, Element::Battery);
            w.draw_line(30, gh - 14, gw - 28, gh - 14, 0, 1, Element::Metal, true);

            for i in 0..9 {
                let px = 48 + i * 28;
                // Mortar base
                fill_rect(w, px - 5, gh - 30, px + 5, gh - 15, Element::Metal);
                fill_rect(w, px - 3, gh - 30, px + 3, gh - 19, Element::Empty);
                // Rocket payload
                fill_rect(w, px - 2, gh - 26, px + 2, gh - 21, Element::Firework);
                // Connecting fuse of varying height so they launch in sequence!
                let fuse_y = gh - 14 - (i % 3) * 2;
                w.draw_line(px, gh - 14, px, gh - 20, 0, 1, Element::Fuse, true);
                if i % 4 == 3 {
                    // Surprise TNT mini-pile near the flank!
                    w.set_cell(px, fuse_y, Element::Fuse);
                }
            }

            // Twin TNT finale boxes on far right
            fill_rect(w, gw - 36, gh - 22, gw - 20, gh - 11, Element::Tnt);
            w.draw_line(gw - 38, gh - 14, gw - 36, gh - 14, 0, 1, Element::Fuse, true);
            w.ignite(32, gh - 14, 2);
        }
        "weather" => {
            // Rocky mountain valley + lake + trees + lightning rod + mercury pond
            fill_rect(w, 0, gh - 12, gw - 1, gh - 1, Element::Stone);
            fill_rect(w, 0, gh - 26, 78, gh - 13, Element::Stone);
            fill_rect(w, 224, gh - 32, gw - 1, gh - 13, Element::Stone);

            // Water lake in the valley
            fill_rect(w, 79, gh - 28, 178, gh - 13, Element::Water);
            fill_rect(w, 79, gh - 16, 178, gh - 13, Element::Sand);

            // Heavy shiny Mercury pool inside stone cup on the right
            fill_rect(w, 184, gh - 28, 220, gh - 13, Element::Stone);
            fill_rect(w, 188, gh - 28, 216, gh - 17, Element::Empty);
            fill_rect(w, 188, gh - 24, 216, gh - 17, Element::Mercury);
            // Floating sand on top of mercury!
            fill_rect(w, 194, gh - 28, 210, gh - 25, Element::Sand);

            // Trees on left hill
            for tx in [22, 46, 66] {
                fill_rect(w, tx - 1, gh - 46, tx + 1, gh - 27, Element::Wood);
                fill_circle(w, tx, gh - 50, 9, Element::Plant);
            }

            // Lightning rod wired straight to a buried TNT cave!
            w.draw_line(266, 68, 266, gh - 33, 0, 1, Element::Metal, true);
            fill_rect(w, 256, gh - 24, 282, gh - 14, Element::Tnt);
            w.draw_line(266, gh - 33, 266, gh - 24, 0, 1, Element::Metal, true);

            // Storm clouds across the sky!
            for (cx, cy, r) in [(58, 34, 18), (82, 32, 16), (132, 38, 20), (158, 35, 16), (222, 36, 19), (262, 34, 18)] {
                fill_circle(w, cx, cy, r, Element::Cloud);
            }
            // Charge the right storm cloud with a battery spark
            w.ignite(262, 34, 3);
        }
        "cryo" => {
            // Stone ground
            fill_rect(w, 0, gh - 10, gw - 1, gh - 1, Element::Stone);

            // Left: Glass tank of Liquid Nitrogen (-196°C) above water/lava!
            fill_rect(w, 24, 28, 110, 76, Element::Glass);
            fill_rect(w, 28, 28, 106, 72, Element::Empty);
            fill_rect(w, 28, 42, 106, 72, Element::Ln2);

            // Center: Bubbling lava pool waiting to be flash-frozen
            fill_rect(w, 28, gh - 38, 162, gh - 11, Element::Stone);
            fill_rect(w, 32, gh - 38, 158, gh - 15, Element::Empty);
            fill_rect(w, 32, gh - 28, 158, gh - 15, Element::Lava);

            // Right: Salt water desalination kettle!
            let kx0 = 196;
            let kx1 = 290;
            let ky0 = gh - 78;
            let ky1 = gh - 34;
            fill_rect(w, kx0 - 4, gh - 18, kx1 + 4, gh - 11, Element::Coal);
            w.ignite((kx0 + kx1) / 2, gh - 14, 36);
            fill_rect(w, kx0, ky0, kx1, ky1, Element::Metal);
            fill_rect(w, kx0 + 5, ky0 + 4, kx1 - 5, ky1 - 5, Element::Empty);
            fill_rect(w, kx0 + 36, ky0, kx0 + 56, ky0 + 5, Element::Empty);
            fill_rect(w, kx0 + 5, ky1 - 22, kx1 - 5, ky1 - 5, Element::SaltWater);
        }
        "foundry" => {
            // Stone foundry floor
            fill_rect(w, 0, gh - 12, gw - 1, gh - 1, Element::Stone);

            // 4 stone crucibles demonstrating real metal alloying!
            let titles_x = [26, 98, 170, 242];
            for (idx, &cx) in titles_x.iter().enumerate() {
                let x0 = cx;
                let x1 = cx + 52;
                let y0 = gh - 74;
                let y1 = gh - 26;
                // Lava / coal furnace underneath
                fill_rect(w, x0 + 4, gh - 22, x1 - 4, gh - 13, Element::Lava);
                // Thick stone crucible
                fill_rect(w, x0, y0, x1, y1, Element::Stone);
                fill_rect(w, x0 + 5, y0, x1 - 5, y1 - 5, Element::Empty);

                match idx {
                    0 => {
                        // Copper + Tin -> Bronze!
                        fill_rect(w, x0 + 7, y1 - 24, x0 + 24, y1 - 7, Element::MoltenCopper);
                        fill_rect(w, x0 + 26, y1 - 24, x1 - 7, y1 - 7, Element::MoltenTin);
                    }
                    1 => {
                        // Copper + Zinc -> Brass!
                        fill_rect(w, x0 + 7, y1 - 24, x0 + 24, y1 - 7, Element::MoltenCopper);
                        fill_rect(w, x0 + 26, y1 - 24, x1 - 7, y1 - 7, Element::MoltenZinc);
                    }
                    2 => {
                        // Molten Metal + Coal -> Steel!
                        fill_rect(w, x0 + 7, y1 - 24, x0 + 28, y1 - 7, Element::MoltenMetal);
                        fill_rect(w, x0 + 30, y1 - 20, x1 - 7, y1 - 7, Element::Coal);
                    }
                    _ => {
                        // Gold + Copper -> Electrum!
                        fill_rect(w, x0 + 7, y1 - 24, x0 + 24, y1 - 7, Element::MoltenGold);
                        fill_rect(w, x0 + 26, y1 - 24, x1 - 7, y1 - 7, Element::MoltenCopper);
                    }
                }
            }
            // Water quenching tank suspended on far upper-right edge? Keep upper ingots as visual showcase!
            fill_rect(w, 34, gh - 96, 70, gh - 84, Element::Copper);
            fill_rect(w, 106, gh - 96, 142, gh - 84, Element::Tin);
            fill_rect(w, 178, gh - 96, 214, gh - 84, Element::Zinc);
            fill_rect(w, 250, gh - 96, 286, gh - 84, Element::Gold);
        }
        "logic" => {
            // Clean dark stone lab frame
            fill_rect(w, 0, gh - 10, gw - 1, gh - 1, Element::Stone);

            // Row 1: Two Switches -> AND (И) -> Wire -> Lamp!
            fill_rect(w, 24, 24, 34, 32, Element::Switch);
            fill_rect(w, 24, 42, 34, 50, Element::Switch);
            w.draw_line(35, 28, 76, 28, 1, 1, Element::Wire, true);
            w.draw_line(35, 46, 76, 46, 1, 1, Element::Wire, true);
            for y in 26..=48 {
                for x in 77..=90 {
                    w.set_cell_with_dir(x, y, Element::NodeAnd, 0);
                }
            }
            w.draw_line(91, 37, 128, 37, 1, 1, Element::Wire, true);
            fill_rect(w, 129, 31, 143, 43, Element::Lamp);
            // Branch into NOT (НЕ) -> Lamp!
            for y in 31..=43 {
                for x in 154..=168 {
                    w.set_cell_with_dir(x, y, Element::NodeNot, 0);
                }
            }
            w.draw_line(144, 37, 153, 37, 1, 1, Element::Wire, true);
            w.draw_line(169, 37, 200, 37, 1, 1, Element::Wire, true);
            fill_rect(w, 201, 31, 215, 43, Element::Lamp);

            // Row 2: Two Switches -> XOR -> Lamp & OR (ИЛИ) -> Lamp!
            fill_rect(w, 24, 74, 34, 82, Element::Switch);
            fill_rect(w, 24, 92, 34, 100, Element::Switch);
            w.draw_line(35, 78, 76, 78, 1, 1, Element::Wire, true);
            w.draw_line(35, 96, 76, 96, 1, 1, Element::Wire, true);
            for y in 76..=98 {
                for x in 77..=90 {
                    w.set_cell_with_dir(x, y, Element::NodeXor, 0);
                }
            }
            w.draw_line(91, 87, 128, 87, 1, 1, Element::Wire, true);
            fill_rect(w, 129, 81, 143, 93, Element::Lamp);

            // Lower OR branch
            w.draw_line(180, 78, 214, 78, 1, 1, Element::Wire, true);
            w.draw_line(180, 96, 214, 96, 1, 1, Element::Wire, true);
            fill_rect(w, 168, 74, 179, 82, Element::Switch);
            fill_rect(w, 168, 92, 179, 100, Element::Switch);
            for y in 76..=98 {
                for x in 215..=228 {
                    w.set_cell_with_dir(x, y, Element::NodeOr, 0);
                }
            }
            w.draw_line(229, 87, 260, 87, 1, 1, Element::Wire, true);
            fill_rect(w, 261, 81, 275, 93, Element::Lamp);

            // Row 3: Battery Clock -> Diode -> T-Latch (Триггер) -> Lamp!
            fill_rect(w, 24, 128, 36, 140, Element::Battery);
            w.draw_line(37, 134, 68, 134, 1, 1, Element::Wire, true);
            for y in 128..=140 {
                for x in 69..=80 {
                    w.set_cell_with_dir(x, y, Element::NodeDiode, 0);
                }
            }
            w.draw_line(81, 134, 114, 134, 1, 1, Element::Wire, true);
            for y in 128..=140 {
                for x in 115..=128 {
                    w.set_cell_with_dir(x, y, Element::NodeLatch, 0);
                }
            }
            w.draw_line(129, 134, 168, 134, 1, 1, Element::Wire, true);
            fill_rect(w, 169, 128, 183, 140, Element::Lamp);

            // Bonus Switch -> Wire -> Firework launcher on bottom-right!
            fill_rect(w, 224, 128, 236, 140, Element::Switch);
            w.draw_line(237, 134, 278, 134, 1, 1, Element::Wire, true);
            fill_rect(w, 279, 128, 290, 140, Element::Firework);

            // Turn one switch on so the board immediately looks alive!
            w.toggle_switch_at(29, 28);
            w.toggle_switch_at(29, 78);
            w.toggle_switch_at(173, 78);
        }
        _ => {}
    }

    // Save initial state as quick snapshot so F9 resets any preset instantly!
    w.save_snapshot();
}
