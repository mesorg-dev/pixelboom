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
        _ => {}
    }

    // Save initial state as quick snapshot so F9 resets any preset instantly!
    w.save_snapshot();
}
