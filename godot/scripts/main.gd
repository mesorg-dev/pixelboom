extends Control

const SIM_WIDTH := 320
const SIM_HEIGHT := 180

enum ToolMode { DRAW, ERASE, IGNITE, EXPLODE, PICK }

var sim: PixelSim
var image: Image
var texture: ImageTexture

var elements: Array = []
var elem_by_id: Dictionary = {}
var elem_buttons: Dictionary = {}
var elem_categories: Dictionary = {}
var category_buttons: Dictionary = {}
var active_category: String = "Все"

var selected_elem: int = 7 # Порох по умолчанию
var brush_radius: int = 5
var brush_shape: int = 0 # 0 = circle, 1 = square
var replace_mode: bool = false
var heat_view: bool = false
var paused: bool = false
var tool_mode: int = ToolMode.DRAW
var sim_substeps: int = 1
var is_android: bool = false

# Mouse state (desktop)
var drawing: bool = false
var erasing: bool = false
var line_mode: bool = false
var line_start: Vector2i = Vector2i.ZERO
var last_grid_pos: Vector2i = Vector2i(-1, -1)
var hover_grid_pos: Vector2i = Vector2i(-1, -1)
var mouse_in_canvas: bool = false

# Multi-touch state (Android)
var touch_last_pos: Dictionary = {}
var last_haptic_ms: int = 0
var prev_shake: float = 0.0

# UI nodes
var safe_margin: MarginContainer
var canvas_holder: Control
var canvas_rect: TextureRect
var cursor_overlay: Control
var btn_pause: Button
var btn_gravity: Button
var btn_heat: Button
var btn_replace: Button
var btn_shape: Button
var btn_tool_draw: Button
var btn_tool_erase: Button
var btn_tool_ignite: Button
var btn_tool_explode: Button
var btn_tool_pick: Button
var slider_brush: HSlider
var lbl_brush: Label
var lbl_status: Label
var lbl_selected: Label
var lbl_toast: Label
var toast_timer: float = 0.0
var palette_row: HBoxContainer
var rng := RandomNumberGenerator.new()

const CATEGORY_TABS := ["Все", "Взрывчатка", "Твёрдые", "Жидкости", "Сыпучие", "Огонь/Ток", "Особые"]
const CATEGORY_ORDER := ["Взрывчатка", "Твёрдые", "Жидкости", "Сыпучие", "Огонь/Ток", "Особые"]

func _ready() -> void:
	rng.randomize()
	is_android = OS.has_feature("android") or OS.get_name() == "Android"

	sim = PixelSim.new()
	add_child(sim)
	sim.init_world(SIM_WIDTH, SIM_HEIGHT)

	var raw_json: String = sim.get_elements_json()
	var parsed = JSON.parse_string(raw_json)
	if parsed is Array:
		elements = parsed
		for item in elements:
			elem_by_id[int(item["id"])] = item

	var bytes: PackedByteArray = sim.render_rgba(false)
	image = Image.create_from_data(SIM_WIDTH, SIM_HEIGHT, false, Image.FORMAT_RGBA8, bytes)
	texture = ImageTexture.create_from_image(image)

	_build_ui()
	_apply_safe_area()
	get_viewport().size_changed.connect(_apply_safe_area)

	sim.load_preset("bunker")
	_select_element(7)
	_refresh_canvas()
	_show_toast("Бункер загружен! Жми [Взрыв] или веди пальцем — рисуй порох и искры")

func _apply_safe_area() -> void:
	if safe_margin == null:
		return
	var left := 0
	var right := 0
	var top := 0
	var bottom := 0
	if is_android:
		var sa := DisplayServer.get_display_safe_area()
		var ws := DisplayServer.window_get_size()
		if ws.x > 0 and ws.y > 0 and sa.size.x > 0 and sa.size.y > 0:
			var vp_size := get_viewport_rect().size
			var sx := vp_size.x / float(ws.x)
			var sy := vp_size.y / float(ws.y)
			left = int(maxf(0.0, sa.position.x * sx))
			top = int(maxf(0.0, sa.position.y * sy))
			right = int(maxf(0.0, (ws.x - (sa.position.x + sa.size.x)) * sx))
			bottom = int(maxf(0.0, (ws.y - (sa.position.y + sa.size.y)) * sy))
	safe_margin.add_theme_constant_override("margin_left", left)
	safe_margin.add_theme_constant_override("margin_right", right)
	safe_margin.add_theme_constant_override("margin_top", top)
	safe_margin.add_theme_constant_override("margin_bottom", bottom)

func _build_ui() -> void:
	var bg := ColorRect.new()
	bg.color = Color(0.048, 0.058, 0.084, 1.0)
	bg.set_anchors_preset(Control.PRESET_FULL_RECT)
	add_child(bg)

	safe_margin = MarginContainer.new()
	safe_margin.set_anchors_preset(Control.PRESET_FULL_RECT)
	add_child(safe_margin)

	var root_vbox := VBoxContainer.new()
	root_vbox.add_theme_constant_override("separation", 0)
	safe_margin.add_child(root_vbox)

	# --- TOP BAR (touch-friendly scrollable strip) ---
	var top_panel := PanelContainer.new()
	top_panel.add_theme_stylebox_override("panel", _make_panel_style(Color(0.085, 0.10, 0.135), Color(0.17, 0.21, 0.28), 0, 1))
	root_vbox.add_child(top_panel)

	var top_scroll := ScrollContainer.new()
	top_scroll.vertical_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	top_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_AUTO
	top_scroll.custom_minimum_size = Vector2(0, 52 if is_android else 46)
	top_panel.add_child(top_scroll)

	var top_margin := MarginContainer.new()
	top_margin.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	top_margin.add_theme_constant_override("margin_left", 8)
	top_margin.add_theme_constant_override("margin_right", 8)
	top_margin.add_theme_constant_override("margin_top", 5)
	top_margin.add_theme_constant_override("margin_bottom", 5)
	top_scroll.add_child(top_margin)

	var top_bar := HBoxContainer.new()
	top_bar.add_theme_constant_override("separation", 6)
	top_margin.add_child(top_bar)

	var title := Label.new()
	title.text = "PIXELBOOM"
	title.add_theme_color_override("font_color", Color(1.0, 0.62, 0.18))
	title.add_theme_font_size_override("font_size", 15)
	top_bar.add_child(title)

	top_bar.add_child(_make_vsep())

	btn_tool_draw = _make_toggle_btn("Кисть", "Рисовать выбранным элементом [D]", true)
	btn_tool_draw.pressed.connect(func(): _set_tool(ToolMode.DRAW))
	top_bar.add_child(btn_tool_draw)

	btn_tool_erase = _make_toggle_btn("Ластик", "Стирать материалы", false)
	btn_tool_erase.pressed.connect(func(): _set_tool(ToolMode.ERASE))
	top_bar.add_child(btn_tool_erase)

	btn_tool_ignite = _make_toggle_btn("Огонь", "Поджечь / пустить искру [E]", false)
	btn_tool_ignite.pressed.connect(func(): _set_tool(ToolMode.IGNITE))
	top_bar.add_child(btn_tool_ignite)

	btn_tool_explode = _make_toggle_btn("Взрыв", "Нажми на экран для взрыва [X]", false)
	btn_tool_explode.pressed.connect(func(): _set_tool(ToolMode.EXPLODE))
	top_bar.add_child(btn_tool_explode)

	btn_tool_pick = _make_toggle_btn("Пипетка", "Взять материал под пальцем [Q]", false)
	btn_tool_pick.pressed.connect(func(): _set_tool(ToolMode.PICK))
	top_bar.add_child(btn_tool_pick)

	top_bar.add_child(_make_vsep())

	btn_shape = _make_btn("●", "Форма кисти: круг / квадрат [B]")
	btn_shape.pressed.connect(_toggle_shape)
	top_bar.add_child(btn_shape)

	var btn_minus := _make_btn("−", "Уменьшить кисть")
	btn_minus.custom_minimum_size = Vector2(36, 36)
	btn_minus.pressed.connect(func(): slider_brush.value = maxf(0.0, slider_brush.value - 1.0))
	top_bar.add_child(btn_minus)

	slider_brush = HSlider.new()
	slider_brush.min_value = 0
	slider_brush.max_value = 18
	slider_brush.step = 1
	slider_brush.value = brush_radius
	slider_brush.custom_minimum_size = Vector2(96, 28)
	slider_brush.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	slider_brush.value_changed.connect(func(v: float):
		brush_radius = int(v)
		lbl_brush.text = "R%d" % brush_radius
		cursor_overlay.queue_redraw()
	)
	top_bar.add_child(slider_brush)

	var btn_plus := _make_btn("+", "Увеличить кисть")
	btn_plus.custom_minimum_size = Vector2(36, 36)
	btn_plus.pressed.connect(func(): slider_brush.value = minf(18.0, slider_brush.value + 1.0))
	top_bar.add_child(btn_plus)

	lbl_brush = Label.new()
	lbl_brush.text = "R%d" % brush_radius
	lbl_brush.custom_minimum_size = Vector2(32, 0)
	lbl_brush.add_theme_color_override("font_color", Color(0.84, 0.89, 0.96))
	lbl_brush.add_theme_font_size_override("font_size", 12)
	top_bar.add_child(lbl_brush)

	top_bar.add_child(_make_vsep())

	btn_pause = _make_btn("Пауза", "Пауза / Продолжить [Space]")
	btn_pause.pressed.connect(_toggle_pause)
	top_bar.add_child(btn_pause)

	var btn_step := _make_btn("Шаг", "Один шаг симуляции [.]")
	btn_step.pressed.connect(_step_once)
	top_bar.add_child(btn_step)

	btn_gravity = _make_toggle_btn("Грав", "Гравитация вкл/выкл [G]", true)
	btn_gravity.pressed.connect(_toggle_gravity)
	top_bar.add_child(btn_gravity)

	btn_heat = _make_toggle_btn("Тепло", "Тепловизор [T]", false)
	btn_heat.pressed.connect(_toggle_heat)
	top_bar.add_child(btn_heat)

	btn_replace = _make_toggle_btn("Замена", "Перезаписывать занятые клетки [R]", false)
	btn_replace.pressed.connect(_toggle_replace)
	top_bar.add_child(btn_replace)

	top_bar.add_child(_make_vsep())

	for p in [
		["Бункер", "bunker", "Стальной бункер с порохом, C4, нитро и фитилём [1]"],
		["Лаб", "lab", "Кислота в стекле, нефть на воде, термит, клон [2]"],
		["Вулкан", "volcano", "Вулкан с лавой, озером и льдом [3]"],
		["Схема", "circuit", "Металлический провод и цепная детонация [4]"],
		["Очист.", "clear", "Очистить поле [C]"],
	]:
		var b := _make_btn(p[0], p[2])
		var preset_id: String = p[1]
		var preset_lbl: String = p[0]
		b.pressed.connect(func(): _load_preset(preset_id, preset_lbl))
		top_bar.add_child(b)

	top_bar.add_child(_make_vsep())

	var btn_save := _make_btn("Снимок", "Сохранить снимок сцены [F5]")
	btn_save.pressed.connect(_save_snap)
	top_bar.add_child(btn_save)

	var btn_load := _make_btn("Сброс", "Вернуть снимок сцены [F9]")
	btn_load.pressed.connect(_load_snap)
	top_bar.add_child(btn_load)

	# --- CENTER CANVAS ---
	canvas_holder = Control.new()
	canvas_holder.size_flags_vertical = Control.SIZE_EXPAND_FILL
	canvas_holder.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	canvas_holder.clip_contents = true
	root_vbox.add_child(canvas_holder)

	canvas_rect = TextureRect.new()
	canvas_rect.texture = texture
	canvas_rect.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	canvas_rect.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	canvas_rect.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	canvas_rect.set_anchors_preset(Control.PRESET_FULL_RECT)
	canvas_rect.mouse_filter = Control.MOUSE_FILTER_STOP
	canvas_rect.mouse_entered.connect(func(): mouse_in_canvas = true)
	canvas_rect.mouse_exited.connect(func():
		mouse_in_canvas = false
		cursor_overlay.queue_redraw()
	)
	canvas_rect.gui_input.connect(_on_canvas_gui_input)
	canvas_holder.add_child(canvas_rect)

	cursor_overlay = Control.new()
	cursor_overlay.set_anchors_preset(Control.PRESET_FULL_RECT)
	cursor_overlay.mouse_filter = Control.MOUSE_FILTER_IGNORE
	cursor_overlay.draw.connect(_draw_cursor_overlay)
	canvas_rect.add_child(cursor_overlay)

	lbl_toast = Label.new()
	lbl_toast.set_anchors_preset(Control.PRESET_TOP_WIDE)
	lbl_toast.offset_top = 10
	lbl_toast.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	lbl_toast.add_theme_font_size_override("font_size", 14)
	lbl_toast.add_theme_color_override("font_color", Color(1.0, 0.9, 0.65, 0.95))
	lbl_toast.add_theme_color_override("font_shadow_color", Color(0, 0, 0, 0.9))
	lbl_toast.add_theme_constant_override("shadow_offset_x", 1)
	lbl_toast.add_theme_constant_override("shadow_offset_y", 1)
	lbl_toast.mouse_filter = Control.MOUSE_FILTER_IGNORE
	canvas_holder.add_child(lbl_toast)

	# --- BOTTOM PALETTE & STATUS ---
	var bot_panel := PanelContainer.new()
	bot_panel.add_theme_stylebox_override("panel", _make_panel_style(Color(0.075, 0.09, 0.122), Color(0.17, 0.21, 0.28), 1, 0))
	root_vbox.add_child(bot_panel)

	var bot_margin := MarginContainer.new()
	bot_margin.add_theme_constant_override("margin_left", 8)
	bot_margin.add_theme_constant_override("margin_right", 8)
	bot_margin.add_theme_constant_override("margin_top", 5)
	bot_margin.add_theme_constant_override("margin_bottom", 6)
	bot_panel.add_child(bot_margin)

	var bot_vbox := VBoxContainer.new()
	bot_vbox.add_theme_constant_override("separation", 5)
	bot_margin.add_child(bot_vbox)

	# Category tabs + live status row
	var tabs_row := HBoxContainer.new()
	tabs_row.add_theme_constant_override("separation", 5)
	bot_vbox.add_child(tabs_row)

	for cat in CATEGORY_TABS:
		var tb := _make_toggle_btn(cat, "", cat == active_category)
		tb.custom_minimum_size = Vector2(0, 30)
		tb.add_theme_font_size_override("font_size", 11)
		var cat_name: String = cat
		tb.pressed.connect(func(): _set_category(cat_name))
		tabs_row.add_child(tb)
		category_buttons[cat_name] = tb

	var mid_spacer := Control.new()
	mid_spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	tabs_row.add_child(mid_spacer)

	lbl_status = Label.new()
	lbl_status.add_theme_font_size_override("font_size", 12)
	lbl_status.add_theme_color_override("font_color", Color(0.70, 0.78, 0.90))
	lbl_status.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	tabs_row.add_child(lbl_status)

	# Scrollable large touch-friendly material chips
	var scroll := ScrollContainer.new()
	scroll.vertical_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_AUTO
	scroll.custom_minimum_size = Vector2(0, 50 if is_android else 44)
	bot_vbox.add_child(scroll)

	palette_row = HBoxContainer.new()
	palette_row.add_theme_constant_override("separation", 6)
	scroll.add_child(palette_row)

	lbl_selected = Label.new()
	lbl_selected.add_theme_font_size_override("font_size", 11)
	lbl_selected.add_theme_color_override("font_color", Color(0.84, 0.89, 0.96))
	lbl_selected.clip_text = true
	bot_vbox.add_child(lbl_selected)

	_build_palette()

func _build_palette() -> void:
	for cat_name in CATEGORY_ORDER:
		for item in elements:
			if bool(item.get("visible", true)) and str(item["category"]) == cat_name:
				var eid := int(item["id"])
				var col := Color8(int(item["r"]), int(item["g"]), int(item["b"]))
				var btn := Button.new()
				btn.text = str(item["name"])
				btn.tooltip_text = "%s — %s" % [str(item["name"]), str(item["desc"])]
				btn.focus_mode = Control.FOCUS_NONE
				btn.custom_minimum_size = Vector2(82 if is_android else 68, 44 if is_android else 38)
				btn.add_theme_font_size_override("font_size", 13 if is_android else 12)
				btn.add_theme_color_override("font_color", Color(0.95, 0.96, 0.99))
				btn.add_theme_color_override("font_hover_color", Color(1.0, 1.0, 1.0))
				btn.set_meta("swatch_color", col)
				btn.pressed.connect(func(): _select_element(eid))
				palette_row.add_child(btn)
				elem_buttons[eid] = btn
				elem_categories[eid] = cat_name
				_style_elem_button(btn, col, false)

func _set_category(cat: String) -> void:
	active_category = cat
	for k in category_buttons.keys():
		_apply_simple_btn_style(category_buttons[k], k == cat)
	for eid in elem_buttons.keys():
		var b: Button = elem_buttons[eid]
		b.visible = (cat == "Все" or str(elem_categories[eid]) == cat)

func _style_elem_button(btn: Button, swatch: Color, active: bool) -> void:
	var bg := Color(0.16, 0.195, 0.26) if active else Color(0.105, 0.125, 0.165)
	var hover_bg := Color(0.20, 0.235, 0.305)
	var border := Color(1.0, 0.72, 0.24) if active else swatch.darkened(0.15)
	var normal := _make_swatch_style(bg, border, 2 if active else 1)
	var hover := _make_swatch_style(hover_bg, swatch.lightened(0.22), 2)
	btn.add_theme_stylebox_override("normal", normal)
	btn.add_theme_stylebox_override("hover", hover)
	btn.add_theme_stylebox_override("pressed", normal)

func _make_swatch_style(bg: Color, border: Color, border_w: int) -> StyleBoxFlat:
	var sb := StyleBoxFlat.new()
	sb.bg_color = bg
	sb.border_color = border
	sb.border_width_left = 7
	sb.border_width_right = border_w
	sb.border_width_top = border_w
	sb.border_width_bottom = border_w
	sb.set_corner_radius_all(6)
	sb.content_margin_left = 10
	sb.content_margin_right = 10
	sb.content_margin_top = 4
	sb.content_margin_bottom = 4
	return sb

func _make_panel_style(bg: Color, border: Color, top_w: int, bot_w: int) -> StyleBoxFlat:
	var sb := StyleBoxFlat.new()
	sb.bg_color = bg
	sb.border_color = border
	sb.border_width_top = top_w
	sb.border_width_bottom = bot_w
	return sb

func _make_btn(label: String, tip: String) -> Button:
	var b := Button.new()
	b.text = label
	b.tooltip_text = tip
	b.focus_mode = Control.FOCUS_NONE
	b.custom_minimum_size = Vector2(0, 40 if is_android else 34)
	b.add_theme_font_size_override("font_size", 12)
	_apply_simple_btn_style(b, false)
	return b

func _make_toggle_btn(label: String, tip: String, on: bool) -> Button:
	var b := _make_btn(label, tip)
	_apply_simple_btn_style(b, on)
	return b

func _apply_simple_btn_style(b: Button, active: bool) -> void:
	var sb := StyleBoxFlat.new()
	sb.bg_color = Color(0.24, 0.38, 0.58) if active else Color(0.125, 0.15, 0.20)
	sb.border_color = Color(0.54, 0.78, 1.0) if active else Color(0.22, 0.27, 0.35)
	sb.set_border_width_all(1)
	sb.set_corner_radius_all(5)
	sb.content_margin_left = 10
	sb.content_margin_right = 10
	sb.content_margin_top = 4
	sb.content_margin_bottom = 4
	var hov := sb.duplicate() as StyleBoxFlat
	hov.bg_color = sb.bg_color.lightened(0.14)
	b.add_theme_stylebox_override("normal", sb)
	b.add_theme_stylebox_override("hover", hov)
	b.add_theme_stylebox_override("pressed", sb)
	b.add_theme_color_override("font_color", Color(1.0, 1.0, 1.0) if active else Color(0.88, 0.92, 0.98))

func _make_vsep() -> VSeparator:
	var s := VSeparator.new()
	s.custom_minimum_size = Vector2(2, 24)
	return s

func _select_element(eid: int) -> void:
	selected_elem = eid
	if tool_mode != ToolMode.DRAW:
		_set_tool(ToolMode.DRAW)
	for id in elem_buttons.keys():
		var b: Button = elem_buttons[id]
		var col: Color = b.get_meta("swatch_color")
		_style_elem_button(b, col, id == eid)
	if elem_by_id.has(eid):
		var info: Dictionary = elem_by_id[eid]
		lbl_selected.text = "%s — %s" % [str(info["name"]), str(info["desc"])]
	cursor_overlay.queue_redraw()

func _set_tool(mode: int) -> void:
	tool_mode = mode
	_apply_simple_btn_style(btn_tool_draw, mode == ToolMode.DRAW)
	_apply_simple_btn_style(btn_tool_erase, mode == ToolMode.ERASE)
	_apply_simple_btn_style(btn_tool_ignite, mode == ToolMode.IGNITE)
	_apply_simple_btn_style(btn_tool_explode, mode == ToolMode.EXPLODE)
	_apply_simple_btn_style(btn_tool_pick, mode == ToolMode.PICK)
	cursor_overlay.queue_redraw()

func _toggle_pause() -> void:
	paused = !paused
	btn_pause.text = "Пуск" if paused else "Пауза"
	_apply_simple_btn_style(btn_pause, paused)
	_show_toast("Пауза" if paused else "Симуляция продолжена")

func _step_once() -> void:
	if not paused:
		_toggle_pause()
	sim.step(1)
	_refresh_canvas()

func _toggle_gravity() -> void:
	var next: bool = not sim.get_gravity()
	sim.set_gravity(next)
	_apply_simple_btn_style(btn_gravity, next)
	_show_toast("Гравитация ВКЛ" if next else "Невесомость ВКЛ")

func _toggle_heat() -> void:
	heat_view = not heat_view
	_apply_simple_btn_style(btn_heat, heat_view)
	_show_toast("Тепловизор ВКЛ" if heat_view else "Обычный вид")

func _toggle_replace() -> void:
	replace_mode = not replace_mode
	_apply_simple_btn_style(btn_replace, replace_mode)
	_show_toast("Замена ВКЛ" if replace_mode else "Замена ВЫКЛ")

func _toggle_shape() -> void:
	brush_shape = 1 - brush_shape
	btn_shape.text = "●" if brush_shape == 0 else "■"
	cursor_overlay.queue_redraw()

func _load_preset(preset_id: String, label: String) -> void:
	if preset_id == "clear":
		sim.clear()
		_show_toast("Поле очищено")
	else:
		sim.load_preset(preset_id)
		_show_toast("Сцена: %s" % label)
	_refresh_canvas()

func _save_snap() -> void:
	sim.save_snapshot()
	_show_toast("Снимок сохранён")

func _load_snap() -> void:
	if sim.load_snapshot():
		_show_toast("Снимок восстановлен")
		_refresh_canvas()
	else:
		_show_toast("Сначала нажми «Снимок»")

func _show_toast(msg: String) -> void:
	lbl_toast.text = msg
	lbl_toast.modulate.a = 1.0
	toast_timer = 2.6

func _get_image_rect() -> Rect2:
	var size := canvas_rect.size
	if size.x <= 0 or size.y <= 0:
		return Rect2(0, 0, SIM_WIDTH, SIM_HEIGHT)
	var scale_x := size.x / float(SIM_WIDTH)
	var scale_y := size.y / float(SIM_HEIGHT)
	var s := minf(scale_x, scale_y)
	var draw_size := Vector2(SIM_WIDTH * s, SIM_HEIGHT * s)
	var offset := (size - draw_size) * 0.5
	return Rect2(offset, draw_size)

func _screen_to_grid(local_pos: Vector2) -> Vector2i:
	var rect := _get_image_rect()
	if rect.size.x <= 0 or rect.size.y <= 0:
		return Vector2i(-1, -1)
	var gx := int(floor((local_pos.x - rect.position.x) / rect.size.x * SIM_WIDTH))
	var gy := int(floor((local_pos.y - rect.position.y) / rect.size.y * SIM_HEIGHT))
	if gx < 0 or gy < 0 or gx >= SIM_WIDTH or gy >= SIM_HEIGHT:
		return Vector2i(-1, -1)
	return Vector2i(gx, gy)

func _apply_tool_at(gp: Vector2i, prev: Vector2i, is_erase_override: bool) -> void:
	if gp.x < 0:
		return
	if is_erase_override or tool_mode == ToolMode.ERASE:
		if prev.x >= 0:
			sim.draw_line(prev.x, prev.y, gp.x, gp.y, brush_radius, brush_shape, 0, true)
		else:
			sim.draw_brush(gp.x, gp.y, brush_radius, brush_shape, 0, true)
		return
	match tool_mode:
		ToolMode.EXPLODE:
			sim.detonate(gp.x, gp.y, maxi(10, brush_radius * 2 + 8), 1.45)
			_trigger_haptic(35)
		ToolMode.IGNITE:
			sim.ignite(gp.x, gp.y, maxi(2, brush_radius))
		ToolMode.PICK:
			var id: int = sim.get_element_at(gp.x, gp.y)
			if id >= 0 and elem_by_id.has(id):
				_select_element(id)
				_show_toast("Выбран: %s" % str(elem_by_id[id]["name"]))
		_:
			if prev.x >= 0:
				sim.draw_line(prev.x, prev.y, gp.x, gp.y, brush_radius, brush_shape, selected_elem, replace_mode)
			else:
				sim.draw_brush(gp.x, gp.y, brush_radius, brush_shape, selected_elem, replace_mode)

func _trigger_haptic(ms: int) -> void:
	if not is_android:
		return
	var now := Time.get_ticks_msec()
	if now - last_haptic_ms > 90:
		last_haptic_ms = now
		Input.vibrate_handheld(ms)

func _input(event: InputEvent) -> void:
	if event is InputEventKey and event.pressed and not event.echo:
		match event.keycode:
			KEY_SPACE: _toggle_pause()
			KEY_PERIOD: _step_once()
			KEY_G: _toggle_gravity()
			KEY_T: _toggle_heat()
			KEY_R: _toggle_replace()
			KEY_B: _toggle_shape()
			KEY_D: _set_tool(ToolMode.DRAW)
			KEY_E: _set_tool(ToolMode.IGNITE)
			KEY_X: _set_tool(ToolMode.EXPLODE)
			KEY_Q: _pick_hovered()
			KEY_C: _load_preset("clear", "Очист.")
			KEY_1: _load_preset("bunker", "Бункер")
			KEY_2: _load_preset("lab", "Лаб")
			KEY_3: _load_preset("volcano", "Вулкан")
			KEY_4: _load_preset("circuit", "Схема")
			KEY_F5: _save_snap()
			KEY_F9: _load_snap()
			KEY_BRACKETLEFT: slider_brush.value = maxf(0.0, slider_brush.value - 1.0)
			KEY_BRACKETRIGHT: slider_brush.value = minf(18.0, slider_brush.value + 1.0)

func _on_canvas_gui_input(event: InputEvent) -> void:
	# Multi-touch support for Android!
	if event is InputEventScreenTouch:
		var local: Vector2 = event.position
		var gp := _screen_to_grid(local)
		if event.pressed:
			touch_last_pos[event.index] = gp
			hover_grid_pos = gp
			mouse_in_canvas = false
			_apply_tool_at(gp, Vector2i(-1, -1), false)
		else:
			touch_last_pos.erase(event.index)
		accept_event()
		return

	if event is InputEventScreenDrag:
		var gp := _screen_to_grid(event.position)
		hover_grid_pos = gp
		if tool_mode != ToolMode.EXPLODE and tool_mode != ToolMode.PICK:
			var prev: Vector2i = touch_last_pos.get(event.index, Vector2i(-1, -1))
			_apply_tool_at(gp, prev, false)
			touch_last_pos[event.index] = gp
		accept_event()
		return

	if event is InputEventMouseButton:
		if event.device == InputEvent.DEVICE_ID_EMULATION:
			return
		var local := canvas_rect.get_local_mouse_position()
		var gp := _screen_to_grid(local)
		if event.button_index == MOUSE_BUTTON_WHEEL_UP and event.pressed:
			slider_brush.value = minf(18.0, slider_brush.value + 1.0)
			accept_event()
			return
		elif event.button_index == MOUSE_BUTTON_WHEEL_DOWN and event.pressed:
			slider_brush.value = maxf(0.0, slider_brush.value - 1.0)
			accept_event()
			return

		if event.button_index == MOUSE_BUTTON_MIDDLE and event.pressed:
			hover_grid_pos = gp
			_pick_hovered()
			accept_event()
			return

		if event.button_index == MOUSE_BUTTON_LEFT:
			if event.pressed and gp.x >= 0:
				if tool_mode == ToolMode.EXPLODE or tool_mode == ToolMode.PICK:
					_apply_tool_at(gp, Vector2i(-1, -1), false)
					_refresh_canvas()
					accept_event()
					return
				elif Input.is_key_pressed(KEY_SHIFT) and tool_mode == ToolMode.DRAW:
					line_mode = true
					line_start = gp
					hover_grid_pos = gp
					cursor_overlay.queue_redraw()
					accept_event()
					return
				else:
					drawing = true
					erasing = false
					last_grid_pos = gp
					_apply_tool_at(gp, Vector2i(-1, -1), false)
					accept_event()
			else:
				if line_mode and gp.x >= 0:
					sim.draw_line(line_start.x, line_start.y, gp.x, gp.y, brush_radius, brush_shape, selected_elem, replace_mode)
				line_mode = false
				drawing = false
				cursor_overlay.queue_redraw()

		elif event.button_index == MOUSE_BUTTON_RIGHT:
			if event.pressed and gp.x >= 0:
				erasing = true
				drawing = true
				last_grid_pos = gp
				_apply_tool_at(gp, Vector2i(-1, -1), true)
				accept_event()
			else:
				erasing = false
				drawing = false

	elif event is InputEventMouseMotion:
		if event.device == InputEvent.DEVICE_ID_EMULATION:
			return
		var local := canvas_rect.get_local_mouse_position()
		var gp := _screen_to_grid(local)
		hover_grid_pos = gp
		if drawing and gp.x >= 0 and not line_mode:
			_apply_tool_at(gp, last_grid_pos, erasing)
			last_grid_pos = gp
		cursor_overlay.queue_redraw()

func _unhandled_input(event: InputEvent) -> void:
	if event is InputEventMouseButton and not event.pressed:
		if event.button_index == MOUSE_BUTTON_LEFT:
			if line_mode and hover_grid_pos.x >= 0:
				sim.draw_line(line_start.x, line_start.y, hover_grid_pos.x, hover_grid_pos.y, brush_radius, brush_shape, selected_elem, replace_mode)
			line_mode = false
			drawing = false
		elif event.button_index == MOUSE_BUTTON_RIGHT:
			erasing = false
			drawing = false

func _pick_hovered() -> void:
	if hover_grid_pos.x < 0:
		return
	var id: int = sim.get_element_at(hover_grid_pos.x, hover_grid_pos.y)
	if id >= 0 and elem_by_id.has(id):
		_select_element(id)
		_show_toast("Выбран: %s" % str(elem_by_id[id]["name"]))

func _process(delta: float) -> void:
	if toast_timer > 0.0:
		toast_timer -= delta
		if toast_timer < 0.7:
			lbl_toast.modulate.a = maxf(0.0, toast_timer / 0.7)
		if toast_timer <= 0.0:
			lbl_toast.text = ""

	# Continuous pouring when holding finger/mouse still
	if tool_mode != ToolMode.EXPLODE and tool_mode != ToolMode.PICK:
		for idx in touch_last_pos.keys():
			var tp: Vector2i = touch_last_pos[idx]
			_apply_tool_at(tp, tp, false)
		if drawing and not line_mode and hover_grid_pos.x >= 0:
			_apply_tool_at(hover_grid_pos, hover_grid_pos, erasing)

	if not paused:
		sim.step(sim_substeps)

	_refresh_canvas()

	var shake: float = sim.get_shake()
	if shake > prev_shake + 1.2:
		_trigger_haptic(24)
	prev_shake = shake
	if shake > 0.05:
		canvas_rect.position = Vector2(rng.randf_range(-shake, shake), rng.randf_range(-shake, shake))
	else:
		canvas_rect.position = Vector2.ZERO

	var hover_text := ""
	if hover_grid_pos.x >= 0:
		var hid: int = sim.get_element_at(hover_grid_pos.x, hover_grid_pos.y)
		var htemp: float = sim.get_temp_at(hover_grid_pos.x, hover_grid_pos.y)
		var hname: String = str(elem_by_id[hid]["name"]) if elem_by_id.has(hid) else "?"
		hover_text = "%s %d°C  |  " % [hname, int(round(htemp))]

	lbl_status.text = "%s%d кл.  |  %d FPS" % [hover_text, sim.get_active_count(), Engine.get_frames_per_second()]

func _refresh_canvas() -> void:
	var bytes: PackedByteArray = sim.render_rgba(heat_view)
	image.set_data(SIM_WIDTH, SIM_HEIGHT, false, Image.FORMAT_RGBA8, bytes)
	texture.update(image)

func _draw_cursor_overlay() -> void:
	var rect := _get_image_rect()
	cursor_overlay.draw_rect(rect.grow(1.0), Color(0.24, 0.29, 0.38, 0.9), false, 1.5)

	if not mouse_in_canvas or hover_grid_pos.x < 0 or is_android:
		return

	var px := rect.size.x / float(SIM_WIDTH)
	var py := rect.size.y / float(SIM_HEIGHT)
	var center := rect.position + Vector2((hover_grid_pos.x + 0.5) * px, (hover_grid_pos.y + 0.5) * py)

	var col := Color(1.0, 0.92, 0.72, 0.9)
	if tool_mode == ToolMode.EXPLODE:
		col = Color(1.0, 0.32, 0.22, 0.95)
	elif tool_mode == ToolMode.IGNITE:
		col = Color(1.0, 0.62, 0.16, 0.95)
	elif tool_mode == ToolMode.ERASE:
		col = Color(0.9, 0.9, 0.95, 0.85)
	elif elem_by_id.has(selected_elem):
		var info: Dictionary = elem_by_id[selected_elem]
		col = Color8(int(info["r"]), int(info["g"]), int(info["b"])).lightened(0.35)
		col.a = 0.9

	var draw_r := (brush_radius + 0.5) * px
	if tool_mode == ToolMode.EXPLODE:
		draw_r = maxi(10, brush_radius * 2 + 8) * px

	if brush_shape == 0 or tool_mode == ToolMode.EXPLODE:
		cursor_overlay.draw_arc(center, maxf(draw_r, 3.0), 0.0, TAU, 32, col, 1.5)
	else:
		var box := Rect2(center - Vector2(draw_r, draw_r), Vector2(draw_r * 2.0, draw_r * 2.0))
		cursor_overlay.draw_rect(box, col, false, 1.5)

	if line_mode:
		var start_p := rect.position + Vector2((line_start.x + 0.5) * px, (line_start.y + 0.5) * py)
		cursor_overlay.draw_line(start_p, center, col, 2.0)
