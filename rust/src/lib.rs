mod elements;
mod presets;
mod world;

use elements::{Element, ELEMENTS};
use godot::prelude::*;
use world::World;

struct PixelBoomExtension;

#[gdextension]
unsafe impl ExtensionLibrary for PixelBoomExtension {}

#[derive(GodotClass)]
#[class(base=Node)]
pub struct PixelSim {
    base: Base<Node>,
    world: World,
}

#[godot_api]
impl INode for PixelSim {
    fn init(base: Base<Node>) -> Self {
        Self {
            base,
            world: World::new(320, 180),
        }
    }
}

#[godot_api]
impl PixelSim {
    #[func]
    fn init_world(&mut self, width: i32, height: i32) {
        let w = width.clamp(64, 640) as usize;
        let h = height.clamp(64, 360) as usize;
        self.world = World::new(w, h);
    }

    #[func]
    fn get_width(&self) -> i32 {
        self.world.width as i32
    }

    #[func]
    fn get_height(&self) -> i32 {
        self.world.height as i32
    }

    #[func]
    fn step(&mut self, substeps: i32) {
        let n = substeps.clamp(1, 6);
        for _ in 0..n {
            self.world.step();
        }
    }

    #[func]
    fn render_rgba(&mut self, heat_view: bool) -> PackedByteArray {
        self.world.render(heat_view);
        PackedByteArray::from(self.world.rgba.as_slice())
    }

    #[func]
    fn draw_brush(&mut self, x: i32, y: i32, radius: i32, shape: i32, elem_id: i32, replace: bool) {
        let elem = Element::from_u8(elem_id.clamp(0, 255) as u8);
        self.world.draw_brush(x, y, radius, shape, elem, replace);
    }

    #[func]
    fn draw_line(
        &mut self,
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
        radius: i32,
        shape: i32,
        elem_id: i32,
        replace: bool,
    ) {
        let elem = Element::from_u8(elem_id.clamp(0, 255) as u8);
        self.world.draw_line(x0, y0, x1, y1, radius, shape, elem, replace);
    }

    #[func]
    fn detonate(&mut self, x: i32, y: i32, radius: i32, power: f32) {
        self.world.explode(x, y, radius, power, 1300.0);
    }

    #[func]
    fn ignite(&mut self, x: i32, y: i32, radius: i32) {
        self.world.ignite(x, y, radius);
    }

    #[func]
    fn get_element_at(&self, x: i32, y: i32) -> i32 {
        if !self.world.in_bounds(x, y) {
            return 0;
        }
        self.world.get(x, y) as i32
    }

    #[func]
    fn get_temp_at(&self, x: i32, y: i32) -> f32 {
        self.world.get_temp(x, y)
    }

    #[func]
    fn get_active_count(&self) -> i32 {
        self.world.active_count as i32
    }

    #[func]
    fn get_debris_count(&self) -> i32 {
        self.world.debris.len() as i32
    }

    #[func]
    fn get_shake(&self) -> f32 {
        self.world.shake
    }

    #[func]
    fn set_gravity(&mut self, enabled: bool) {
        self.world.gravity_enabled = enabled;
    }

    #[func]
    fn get_gravity(&self) -> bool {
        self.world.gravity_enabled
    }

    #[func]
    fn load_preset(&mut self, name: GString) {
        let s = name.to_string();
        presets::load_preset(&mut self.world, &s);
    }

    #[func]
    fn clear(&mut self) {
        self.world.clear();
    }

    #[func]
    fn draw_rect(
        &mut self,
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
        thickness: i32,
        filled: bool,
        elem_id: i32,
        replace: bool,
    ) {
        let elem = Element::from_u8(elem_id.clamp(0, 255) as u8);
        self.world.draw_rect(x0, y0, x1, y1, thickness, filled, elem, replace);
    }

    #[func]
    fn flood_fill(&mut self, x: i32, y: i32, elem_id: i32) -> i32 {
        let elem = Element::from_u8(elem_id.clamp(0, 255) as u8);
        self.world.flood_fill(x, y, elem) as i32
    }

    #[func]
    fn push_undo(&mut self) {
        self.world.push_undo();
    }

    #[func]
    fn undo(&mut self) -> bool {
        self.world.undo()
    }

    #[func]
    fn redo(&mut self) -> bool {
        self.world.redo()
    }

    #[func]
    fn can_undo(&self) -> bool {
        self.world.can_undo()
    }

    #[func]
    fn can_redo(&self) -> bool {
        self.world.can_redo()
    }

    #[func]
    fn save_snapshot(&mut self) {
        self.world.save_snapshot();
    }

    #[func]
    fn load_snapshot(&mut self) -> bool {
        self.world.load_snapshot()
    }

    #[func]
    fn get_elements_json(&self) -> GString {
        let mut out = String::from("[");
        for (idx, e) in ELEMENTS.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            out.push_str(&format!(
                "{{\"id\":{},\"key\":\"{}\",\"name\":\"{}\",\"category\":\"{}\",\"r\":{},\"g\":{},\"b\":{},\"desc\":\"{}\",\"visible\":{}}}",
                e.id, e.key, e.name, e.category, e.color[0], e.color[1], e.color[2], e.description, e.palette_visible
            ));
        }
        out.push(']');
        GString::from(&out)
    }
}
