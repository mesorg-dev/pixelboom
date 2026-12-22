extends Control

const SIM_WIDTH := 320
const SIM_HEIGHT := 180
const SETTINGS_PATH := "user://settings.cfg"

enum ToolMode { DRAW, ERASE, IGNITE, EXPLODE, PICK }

const SPEED_STEPS := [0.1, 0.25, 0.5, 1.0, 2.0]
const SPEED_LABELS := ["0.1x", "0.25x", "0.5x", "1x", "2x"]
const UI_SCALE_LABELS := ["M", "L", "XL"]

const CATEGORY_TABS := ["Все", "Взрывчатка", "Твёрдые", "Жидкости", "Сыпучие", "Огонь/Ток", "Особые"]
const CATEGORY_ORDER := ["Взрывчатка", "Твёрдые", "Жидкости", "Сыпучие", "Огонь/Ток", "Особые"]

var sim: PixelSim
var image: Image
var texture: ImageTexture

var elements: Array = []
var elem_by_id: Dictionary = {}
var elem_buttons: Dictionary = {}
var elem_categories: Dictionary = {}
var category_buttons: Dictionary = {}
var speed_buttons: Dictionary = {}
var scale_buttons: Dictionary = {}

# Persistent / shared UI state
var active_category: String = "Все"
var selected_elem: int = 7 # Порох по умолчанию
var brush_radius: int = 5
var brush_shape: int = 0 # 0 = circle, 1 = square
var replace_mode: bool = false
var heat_view: bool = false
var paused: bool = false
var tool_mode: int = ToolMode.DRAW
var sim_speed_idx: int = 3 # 1x default
var sim_accum: float = 0.0
const BASE_STEP_HZ := 60.0

var is_android: bool = false
var ui_scale_mode: int = 1 # 0=M, 1=L, 2=XL
var menu_hidden: bool = false
var palette_hidden: bool = false
var drawer_open: bool = false

# Mouse state (desktop)
var drawing: bool = false
var erasing: bool = false
var line_mode: bool = false
var line_start: Vector2i = Vector2i.ZERO
var last_grid_pos: Vector2i = Vector2i(-1, -1)
var hover_grid_pos: Vector2i = Vector2i(-1, -1)
var inspect_grid_pos: Vector2i = Vector2i(-1, -1)
var mouse_in_canvas: bool = false

# Multi-touch state (Android)
var touch_last_pos: Dictionary = {}
var last_haptic_ms: int = 0
var prev_shake: float = 0.0

# UI nodes (rebuilt on scale change)
var ui_root: Control
var safe_margin: MarginContainer
var top_panel: PanelContainer
var bot_panel: PanelContainer
var palette_content: VBoxContainer
var drawer_layer: Control
var drawer_panel: PanelContainer
var floating_hud: Control
var floating_lbl_status: Label
var floating_btn_speed: Button
var floating_btn_pause: Button
var btn_palette_toggle: Button
var btn_drawer_toggle: Button

var canvas_holder: Control
var canvas_rect: TextureRect
var cursor_overlay: Control

var btn_pause: Button
var btn_drawer_pause: Button
var btn_speed: Button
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
var toast_text_cache: String = ""
var palette_row: HBoxContainer
var rng := RandomNumberGenerator.new()

func _ready() -> void:
	rng.randomize()
	is_android = OS.has_feature("android") or OS.get_name() == "Android"
	ui_scale_mode = 1 if is_android else 0
	_load_settings()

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

	_rebuild_ui()
	get_viewport().size_changed.connect(_apply_safe_area)

	sim.load_preset("bunker")
	_select_element(selected_elem)
	_refresh_canvas()
	_show_toast("Попробуй сцену «Чайник» в меню «Ещё» — вода кипит и пускает пар!")

func _load_settings() -> void:
	var cfg := ConfigFile.new()
	if cfg.load(SETTINGS_PATH) == OK:
		ui_scale_mode = clampi(int(cfg.get_value("ui", "scale_mode", ui_scale_mode)), 0, 2)

func _save_settings() -> void:
	var cfg := ConfigFile.new()
	cfg.set_value("ui", "scale_mode", ui_scale_mode)
	cfg.save(SETTINGS_PATH)

func _m() -> Dictionary:
	# Layout metrics tuned for landscape Android phones (1280x720 virtual height)
	match ui_scale_mode:
		0: # M (desktop / compact)
			return {
				"font": 13, "font_sm": 12, "font_title": 15, "font_toast": 15,
				"btn_h": 36, "btn_sq": 36, "tab_h": 32,
				"chip_w": 82, "chip_h": 40,
				"pad_x": 10, "pad_y": 5, "sep": 6,
				"slider_w": 110, "slider_h": 28, "grabber": 20, "track": 6,
				"bar_pad": 5, "drawer_w": 520, "btn_pad_x": 11,
				"float_pad": 10, "chip_border": 7,
			}
		2: # XL (maximum comfort)
			return {
				"font": 21, "font_sm": 17, "font_title": 22, "font_toast": 20,
				"btn_h": 62, "btn_sq": 62, "tab_h": 50,
				"chip_w": 126, "chip_h": 64,
				"pad_x": 12, "pad_y": 7, "sep": 8,
				"slider_w": 165, "slider_h": 48, "grabber": 34, "track": 10,
				"bar_pad": 7, "drawer_w": 760, "btn_pad_x": 16,
				"float_pad": 14, "chip_border": 10,
			}
		_: # L (default on Android!)
			return {
				"font": 17, "font_sm": 15, "font_title": 19, "font_toast": 18,
				"btn_h": 52, "btn_sq": 52, "tab_h": 44,
				"chip_w": 108, "chip_h": 54,
				"pad_x": 10, "pad_y": 6, "sep": 7,
				"slider_w": 140, "slider_h": 42, "grabber": 28, "track": 8,
				"bar_pad": 6, "drawer_w": 660, "btn_pad_x": 14,
				"float_pad": 12, "chip_border": 9,
			}

func _rebuild_ui() -> void:
	if ui_root != null:
		ui_root.queue_free()
	elem_buttons.clear()
	elem_categories.clear()
	category_buttons.clear()
	speed_buttons.clear()
	scale_buttons.clear()

	var m := _m()

	ui_root = Control.new()
	ui_root.set_anchors_preset(Control.PRESET_FULL_RECT)
	ui_root.mouse_filter = Control.MOUSE_FILTER_PASS
	add_child(ui_root)

	var bg := ColorRect.new()
	bg.color = Color(0.048, 0.058, 0.084, 1.0)
	bg.set_anchors_preset(Control.PRESET_FULL_RECT)
	bg.mouse_filter = Control.MOUSE_FILTER_IGNORE
	ui_root.add_child(bg)

	safe_margin = MarginContainer.new()
	safe_margin.set_anchors_preset(Control.PRESET_FULL_RECT)
	safe_margin.mouse_filter = Control.MOUSE_FILTER_PASS
	ui_root.add_child(safe_margin)

	var root_vbox := VBoxContainer.new()
	root_vbox.add_theme_constant_override("separation", 0)
	root_vbox.mouse_filter = Control.MOUSE_FILTER_PASS
	safe_margin.add_child(root_vbox)

	# --- TOP BAR (big, clean, swipe-friendly) ---
	top_panel = PanelContainer.new()
	top_panel.add_theme_stylebox_override("panel", _make_panel_style(Color(0.08, 0.098, 0.135), Color(0.20, 0.25, 0.34), 0, 1))
	root_vbox.add_child(top_panel)

	var top_outer := HBoxContainer.new()
	top_outer.add_theme_constant_override("separation", m["sep"])
	var top_outer_margin := MarginContainer.new()
	top_outer_margin.add_theme_constant_override("margin_left", m["pad_x"])
	top_outer_margin.add_theme_constant_override("margin_right", m["pad_x"])
	top_outer_margin.add_theme_constant_override("margin_top", m["bar_pad"])
	top_outer_margin.add_theme_constant_override("margin_bottom", m["bar_pad"])
	top_panel.add_child(top_outer_margin)
	top_outer_margin.add_child(top_outer)

	# Pinned left controls: hide menu + more drawer
	var btn_hide := _make_btn("Скрыть", "Скрыть всё меню для полного экрана [H]", m)
	btn_hide.pressed.connect(_toggle_menu_hidden)
	_apply_accent_btn_style(btn_hide, Color(0.16, 0.20, 0.28), Color(0.35, 0.44, 0.58), m)
	top_outer.add_child(btn_hide)

	btn_drawer_toggle = _make_toggle_btn("Ещё", "Сцены, время, физика и размер UI", drawer_open, m)
	btn_drawer_toggle.pressed.connect(_toggle_drawer)
	top_outer.add_child(btn_drawer_toggle)

	top_outer.add_child(_make_vsep(m))

	# Swipeable middle strip: core tools + brush size
	var top_scroll := ScrollContainer.new()
	top_scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	top_scroll.vertical_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	top_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_AUTO
	top_scroll.custom_minimum_size = Vector2(0, m["btn_h"] + 2)
	top_outer.add_child(top_scroll)

	var top_bar := HBoxContainer.new()
	top_bar.add_theme_constant_override("separation", m["sep"])
	top_bar.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	top_scroll.add_child(top_bar)

	btn_tool_draw = _make_toggle_btn("Кисть", "Рисовать выбранным элементом [D]", tool_mode == ToolMode.DRAW, m, true)
	btn_tool_draw.pressed.connect(func(): _set_tool(ToolMode.DRAW))
	top_bar.add_child(btn_tool_draw)

	btn_tool_erase = _make_toggle_btn("Ластик", "Стирать материалы", tool_mode == ToolMode.ERASE, m, true)
	btn_tool_erase.pressed.connect(func(): _set_tool(ToolMode.ERASE))
	top_bar.add_child(btn_tool_erase)

	btn_tool_ignite = _make_toggle_btn("Огонь", "Поджечь / нагреть / пустить искру [E]", tool_mode == ToolMode.IGNITE, m, true)
	btn_tool_ignite.pressed.connect(func(): _set_tool(ToolMode.IGNITE))
	top_bar.add_child(btn_tool_ignite)

	btn_tool_explode = _make_toggle_btn("Взрыв", "Нажми на экран для взрыва [X]", tool_mode == ToolMode.EXPLODE, m, true)
	btn_tool_explode.pressed.connect(func(): _set_tool(ToolMode.EXPLODE))
	top_bar.add_child(btn_tool_explode)

	btn_tool_pick = _make_toggle_btn("Пипетка", "Взять материал под пальцем [Q]", tool_mode == ToolMode.PICK, m, true)
	btn_tool_pick.pressed.connect(func(): _set_tool(ToolMode.PICK))
	top_bar.add_child(btn_tool_pick)

	top_bar.add_child(_make_vsep(m))

	btn_shape = _make_btn("●" if brush_shape == 0 else "■", "Форма кисти: круг / квадрат [B]", m, true)
	btn_shape.custom_minimum_size = Vector2(m["btn_sq"], m["btn_h"])
	btn_shape.pressed.connect(_toggle_shape)
	top_bar.add_child(btn_shape)

	var btn_minus := _make_btn("−", "Уменьшить кисть", m, true)
	btn_minus.custom_minimum_size = Vector2(m["btn_sq"], m["btn_h"])
	btn_minus.pressed.connect(func(): slider_brush.value = maxf(0.0, slider_brush.value - 1.0))
	top_bar.add_child(btn_minus)

	slider_brush = HSlider.new()
	slider_brush.min_value = 0
	slider_brush.max_value = 20
	slider_brush.step = 1
	slider_brush.value = brush_radius
	slider_brush.custom_minimum_size = Vector2(m["slider_w"], m["slider_h"])
	slider_brush.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	slider_brush.mouse_filter = Control.MOUSE_FILTER_STOP
	_style_slider(slider_brush, m)
	slider_brush.value_changed.connect(func(v: float):
		brush_radius = int(v)
		lbl_brush.text = "R%d" % brush_radius
		cursor_overlay.queue_redraw()
	)
	top_bar.add_child(slider_brush)

	var btn_plus := _make_btn("+", "Увеличить кисть", m, true)
	btn_plus.custom_minimum_size = Vector2(m["btn_sq"], m["btn_h"])
	btn_plus.pressed.connect(func(): slider_brush.value = minf(20.0, slider_brush.value + 1.0))
	top_bar.add_child(btn_plus)

	lbl_brush = Label.new()
	lbl_brush.text = "R%d" % brush_radius
	lbl_brush.custom_minimum_size = Vector2(58 if ui_scale_mode == 2 else (48 if ui_scale_mode == 1 else 36), 0)
	lbl_brush.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	lbl_brush.add_theme_color_override("font_color", Color(0.90, 0.94, 1.0))
	lbl_brush.add_theme_font_size_override("font_size", m["font"])
	top_bar.add_child(lbl_brush)

	# Pinned right controls: speed cycle + pause
	top_outer.add_child(_make_vsep(m))

	btn_speed = _make_toggle_btn(SPEED_LABELS[sim_speed_idx], "Скорость времени (0.1x — 2x) [S]", sim_speed_idx != 3, m)
	btn_speed.pressed.connect(_cycle_speed)
	top_outer.add_child(btn_speed)

	btn_pause = _make_toggle_btn("Пуск" if paused else "Пауза", "Пауза / Продолжить [Space]", paused, m)
	btn_pause.pressed.connect(_toggle_pause)
	top_outer.add_child(btn_pause)

	# --- CENTER CANVAS ---
	canvas_holder = Control.new()
	canvas_holder.size_flags_vertical = Control.SIZE_EXPAND_FILL
	canvas_holder.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	canvas_holder.clip_contents = true
	canvas_holder.mouse_filter = Control.MOUSE_FILTER_PASS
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

	# Floating toast message
	lbl_toast = Label.new()
	lbl_toast.set_anchors_preset(Control.PRESET_TOP_WIDE)
	lbl_toast.offset_top = 12
	lbl_toast.offset_left = 20
	lbl_toast.offset_right = -20
	lbl_toast.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	lbl_toast.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	lbl_toast.add_theme_font_size_override("font_size", m["font_toast"])
	lbl_toast.add_theme_color_override("font_color", Color(1.0, 0.92, 0.68, 0.96))
	lbl_toast.add_theme_color_override("font_shadow_color", Color(0, 0, 0, 0.92))
	lbl_toast.add_theme_constant_override("shadow_offset_x", 2)
	lbl_toast.add_theme_constant_override("shadow_offset_y", 2)
	lbl_toast.mouse_filter = Control.MOUSE_FILTER_IGNORE
	lbl_toast.text = toast_text_cache if toast_timer > 0.0 else ""
	canvas_holder.add_child(lbl_toast)

	# --- BOTTOM PALETTE (collapsible!) ---
	bot_panel = PanelContainer.new()
	bot_panel.add_theme_stylebox_override("panel", _make_panel_style(Color(0.072, 0.088, 0.122), Color(0.20, 0.25, 0.34), 1, 0))
	root_vbox.add_child(bot_panel)

	var bot_margin := MarginContainer.new()
	bot_margin.add_theme_constant_override("margin_left", m["pad_x"])
	bot_margin.add_theme_constant_override("margin_right", m["pad_x"])
	bot_margin.add_theme_constant_override("margin_top", m["bar_pad"])
	bot_margin.add_theme_constant_override("margin_bottom", m["pad_y"])
	bot_panel.add_child(bot_margin)

	var bot_vbox := VBoxContainer.new()
	bot_vbox.add_theme_constant_override("separation", m["sep"])
	bot_margin.add_child(bot_vbox)

	# Top row of bottom bar: collapse palette button + swipeable category tabs + status badge
	var tabs_outer := HBoxContainer.new()
	tabs_outer.add_theme_constant_override("separation", m["sep"])
	bot_vbox.add_child(tabs_outer)

	btn_palette_toggle = _make_btn("▲" if palette_hidden else "▼", "Свернуть / развернуть палитру [Tab]", m)
	btn_palette_toggle.custom_minimum_size = Vector2(m["btn_sq"], m["tab_h"])
	btn_palette_toggle.pressed.connect(_toggle_palette_hidden)
	tabs_outer.add_child(btn_palette_toggle)

	var tabs_scroll := ScrollContainer.new()
	tabs_scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	tabs_scroll.vertical_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	tabs_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_AUTO
	tabs_scroll.custom_minimum_size = Vector2(0, m["tab_h"] + 2)
	tabs_outer.add_child(tabs_scroll)

	var tabs_row := HBoxContainer.new()
	tabs_row.add_theme_constant_override("separation", m["sep"])
	tabs_row.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	tabs_scroll.add_child(tabs_row)

	for cat in CATEGORY_TABS:
		var tb := _make_toggle_btn(cat, "", cat == active_category, m, true)
		tb.custom_minimum_size = Vector2(0, m["tab_h"])
		tb.add_theme_font_size_override("font_size", m["font_sm"])
		var cat_name: String = cat
		tb.pressed.connect(func():
			if palette_hidden:
				_toggle_palette_hidden()
			_set_category(cat_name)
		)
		tabs_row.add_child(tb)
		category_buttons[cat_name] = tb

	lbl_status = Label.new()
	lbl_status.add_theme_font_size_override("font_size", m["font_sm"])
	lbl_status.add_theme_color_override("font_color", Color(0.78, 0.86, 0.96))
	lbl_status.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	lbl_status.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
	tabs_outer.add_child(lbl_status)

	# Collapsible palette body (material chips + selected description)
	palette_content = VBoxContainer.new()
	palette_content.add_theme_constant_override("separation", 4)
	bot_vbox.add_child(palette_content)

	var scroll := ScrollContainer.new()
	scroll.vertical_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_AUTO
	scroll.custom_minimum_size = Vector2(0, m["chip_h"] + 4)
	palette_content.add_child(scroll)

	palette_row = HBoxContainer.new()
	palette_row.add_theme_constant_override("separation", m["sep"])
	palette_row.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	scroll.add_child(palette_row)

	lbl_selected = Label.new()
	lbl_selected.add_theme_font_size_override("font_size", m["font_sm"])
	lbl_selected.add_theme_color_override("font_color", Color(0.84, 0.90, 0.98))
	lbl_selected.clip_text = true
	palette_content.add_child(lbl_selected)

	_build_palette(m)

	# --- FLOATING "ЕЩЁ" DRAWER ---
	_build_drawer(m)

	# --- FLOATING HUD WHEN MENU IS HIDDEN ---
	_build_floating_hud(m)

	# Restore current visual states
	_set_category(active_category)
	_select_element(selected_elem, false)
	_apply_visibility_state()
	_apply_safe_area()

func _build_drawer(m: Dictionary) -> void:
	drawer_layer = Control.new()
	drawer_layer.set_anchors_preset(Control.PRESET_FULL_RECT)
	drawer_layer.mouse_filter = Control.MOUSE_FILTER_IGNORE
	safe_margin.add_child(drawer_layer)

	# Transparent scrim catches taps outside the drawer
	var scrim := ColorRect.new()
	scrim.color = Color(0.0, 0.0, 0.0, 0.35)
	scrim.set_anchors_preset(Control.PRESET_FULL_RECT)
	scrim.mouse_filter = Control.MOUSE_FILTER_STOP
	scrim.gui_input.connect(func(ev: InputEvent):
		if (ev is InputEventMouseButton and ev.pressed) or (ev is InputEventScreenTouch and ev.pressed):
			_set_drawer_open(false)
	)
	drawer_layer.add_child(scrim)

	drawer_panel = PanelContainer.new()
	var d_style := StyleBoxFlat.new()
	d_style.bg_color = Color(0.075, 0.092, 0.132, 0.96)
	d_style.border_color = Color(0.30, 0.42, 0.60, 0.95)
	d_style.set_border_width_all(2)
	d_style.set_corner_radius_all(12)
	d_style.content_margin_left = m["pad_x"] + 6
	d_style.content_margin_right = m["pad_x"] + 6
	d_style.content_margin_top = m["pad_y"] + 6
	d_style.content_margin_bottom = m["pad_y"] + 6
	drawer_panel.add_theme_stylebox_override("panel", d_style)
	drawer_panel.custom_minimum_size = Vector2(m["drawer_w"], 0)
	drawer_panel.position = Vector2(m["pad_x"], m["btn_h"] + m["bar_pad"] * 2 + 8)
	drawer_panel.mouse_filter = Control.MOUSE_FILTER_STOP
	drawer_layer.add_child(drawer_panel)

	var d_scroll := ScrollContainer.new()
	d_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	d_scroll.vertical_scroll_mode = ScrollContainer.SCROLL_MODE_AUTO
	d_scroll.custom_minimum_size = Vector2(m["drawer_w"] - 24, 0)
	drawer_panel.add_child(d_scroll)

	var dv := VBoxContainer.new()
	dv.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	dv.add_theme_constant_override("separation", m["sep"] + 2)
	d_scroll.add_child(dv)

	# Header
	var hdr := HBoxContainer.new()
	hdr.add_theme_constant_override("separation", m["sep"])
	dv.add_child(hdr)

	var title := Label.new()
	title.text = "PIXELBOOM — Меню"
	title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	title.add_theme_font_size_override("font_size", m["font_title"])
	title.add_theme_color_override("font_color", Color(1.0, 0.72, 0.28))
	hdr.add_child(title)

	var btn_close := _make_btn("Закрыть", "", m)
	btn_close.pressed.connect(func(): _set_drawer_open(false))
	hdr.add_child(btn_close)

	# Section: Time speed
	dv.add_child(_make_section_label("Скорость времени", m))
	var row_speed := HFlowContainer.new()
	row_speed.add_theme_constant_override("h_separation", m["sep"])
	row_speed.add_theme_constant_override("v_separation", m["sep"])
	dv.add_child(row_speed)

	for i in range(SPEED_STEPS.size()):
		var sb := _make_toggle_btn(SPEED_LABELS[i], "", i == sim_speed_idx, m)
		var idx := i
		sb.pressed.connect(func(): _set_speed_idx(idx))
		row_speed.add_child(sb)
		speed_buttons[idx] = sb

	btn_drawer_pause = _make_toggle_btn("Пуск" if paused else "Пауза", "", paused, m)
	btn_drawer_pause.pressed.connect(_toggle_pause)
	row_speed.add_child(btn_drawer_pause)

	var btn_step := _make_btn("Шаг", "Один шаг симуляции [.]", m)
	btn_step.pressed.connect(_step_once)
	row_speed.add_child(btn_step)

	# Section: Physics & View
	dv.add_child(_make_section_label("Физика и вид", m))
	var row_phys := HFlowContainer.new()
	row_phys.add_theme_constant_override("h_separation", m["sep"])
	row_phys.add_theme_constant_override("v_separation", m["sep"])
	dv.add_child(row_phys)

	btn_gravity = _make_toggle_btn("Гравитация", "Вкл/выкл гравитацию [G]", sim.get_gravity(), m)
	btn_gravity.pressed.connect(_toggle_gravity)
	row_phys.add_child(btn_gravity)

	btn_heat = _make_toggle_btn("Тепловизор", "Показать температуру [T]", heat_view, m)
	btn_heat.pressed.connect(_toggle_heat)
	row_phys.add_child(btn_heat)

	btn_replace = _make_toggle_btn("Замена", "Перезаписывать занятые клетки [R]", replace_mode, m)
	btn_replace.pressed.connect(_toggle_replace)
	row_phys.add_child(btn_replace)

	# Section: Presets
	dv.add_child(_make_section_label("Сцены", m))
	var row_presets := HFlowContainer.new()
	row_presets.add_theme_constant_override("h_separation", m["sep"])
	row_presets.add_theme_constant_override("v_separation", m["sep"])
	dv.add_child(row_presets)

	for p in [
		["Чайник", "kettle", "Металлический чайник на углях — кипение и пар! [5]"],
		["Бункер", "bunker", "Стальной бункер с порохом, C4, нитро и фитилём [1]"],
		["Лаб", "lab", "Кислота в стекле, нефть на воде, термит, клон [2]"],
		["Вулкан", "volcano", "Вулкан с лавой, озером и льдом [3]"],
		["Схема", "circuit", "Металлический провод и цепная детонация [4]"],
		["Очистить", "clear", "Очистить поле [C]"],
	]:
		var b := _make_btn(p[0], p[2], m)
		var preset_id: String = p[1]
		var preset_lbl: String = p[0]
		if preset_id == "kettle":
			_apply_accent_btn_style(b, Color(0.18, 0.30, 0.44), Color(0.45, 0.78, 1.0), m)
		elif preset_id == "clear":
			_apply_accent_btn_style(b, Color(0.32, 0.14, 0.16), Color(0.75, 0.35, 0.38), m)
		b.pressed.connect(func():
			_load_preset(preset_id, preset_lbl)
			_set_drawer_open(false)
		)
		row_presets.add_child(b)

	# Section: Snapshots + UI Scale + Fullscreen
	dv.add_child(_make_section_label("Снимок и размер интерфейса", m))
	var row_misc := HFlowContainer.new()
	row_misc.add_theme_constant_override("h_separation", m["sep"])
	row_misc.add_theme_constant_override("v_separation", m["sep"])
	dv.add_child(row_misc)

	var btn_save := _make_btn("Сохранить", "Сохранить снимок [F5]", m)
	btn_save.pressed.connect(_save_snap)
	row_misc.add_child(btn_save)

	var btn_load := _make_btn("Сбросить", "Вернуть снимок [F9]", m)
	btn_load.pressed.connect(_load_snap)
	row_misc.add_child(btn_load)

	for i in range(UI_SCALE_LABELS.size()):
		var ub := _make_toggle_btn("UI: %s" % UI_SCALE_LABELS[i], "Размер кнопок и текста", i == ui_scale_mode, m)
		var mode := i
		ub.pressed.connect(func(): _set_ui_scale_mode(mode))
		row_misc.add_child(ub)
		scale_buttons[mode] = ub

	var btn_full := _make_btn("Скрыть всё", "Полный экран [H]", m)
	btn_full.pressed.connect(func():
		_set_drawer_open(false)
		_set_menu_hidden(true)
	)
	row_misc.add_child(btn_full)

func _build_floating_hud(m: Dictionary) -> void:
	floating_hud = Control.new()
	floating_hud.set_anchors_preset(Control.PRESET_FULL_RECT)
	floating_hud.mouse_filter = Control.MOUSE_FILTER_IGNORE
	safe_margin.add_child(floating_hud)

	var fm := MarginContainer.new()
	fm.set_anchors_preset(Control.PRESET_TOP_WIDE)
	fm.add_theme_constant_override("margin_left", m["float_pad"])
	fm.add_theme_constant_override("margin_right", m["float_pad"])
	fm.add_theme_constant_override("margin_top", m["float_pad"])
	fm.mouse_filter = Control.MOUSE_FILTER_IGNORE
	floating_hud.add_child(fm)

	var frow := HBoxContainer.new()
	frow.add_theme_constant_override("separation", m["sep"])
	frow.mouse_filter = Control.MOUSE_FILTER_IGNORE
	fm.add_child(frow)

	# Top-left: Show menu pill
	var btn_show := _make_btn("Меню", "Показать интерфейс [H]", m)
	btn_show.modulate.a = 0.92
	_apply_accent_btn_style(btn_show, Color(0.10, 0.14, 0.22, 0.92), Color(0.45, 0.68, 0.96), m)
	btn_show.pressed.connect(func(): _set_menu_hidden(false))
	frow.add_child(btn_show)

	var f_spacer := Control.new()
	f_spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	f_spacer.mouse_filter = Control.MOUSE_FILTER_IGNORE
	frow.add_child(f_spacer)

	# Top-right compact pill: live status/temp + speed + pause
	var stat_pill := PanelContainer.new()
	var sp := StyleBoxFlat.new()
	sp.bg_color = Color(0.06, 0.08, 0.12, 0.78)
	sp.border_color = Color(0.28, 0.36, 0.48, 0.78)
	sp.set_border_width_all(1)
	sp.set_corner_radius_all(8)
	sp.content_margin_left = 10
	sp.content_margin_right = 10
	sp.content_margin_top = 4
	sp.content_margin_bottom = 4
	stat_pill.add_theme_stylebox_override("panel", sp)
	stat_pill.mouse_filter = Control.MOUSE_FILTER_IGNORE
	frow.add_child(stat_pill)

	floating_lbl_status = Label.new()
	floating_lbl_status.add_theme_font_size_override("font_size", m["font_sm"])
	floating_lbl_status.add_theme_color_override("font_color", Color(0.90, 0.94, 1.0))
	floating_lbl_status.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
	stat_pill.add_child(floating_lbl_status)

	floating_btn_speed = _make_toggle_btn(SPEED_LABELS[sim_speed_idx], "Скорость времени", sim_speed_idx != 3, m)
	floating_btn_speed.modulate.a = 0.88
	floating_btn_speed.pressed.connect(_cycle_speed)
	frow.add_child(floating_btn_speed)

	floating_btn_pause = _make_toggle_btn("Пуск" if paused else "Пауза", "Пауза", paused, m)
	floating_btn_pause.modulate.a = 0.88
	floating_btn_pause.pressed.connect(_toggle_pause)
	frow.add_child(floating_btn_pause)

func _apply_safe_area() -> void:
	if safe_margin == null:
		return
	var left := 0
	var right := 0
	var top := 0
	var bottom := 0
	var vp_size := get_viewport_rect().size
	if is_android:
		var sa := DisplayServer.get_display_safe_area()
		var ws := DisplayServer.window_get_size()
		if ws.x > 0 and ws.y > 0 and sa.size.x > 0 and sa.size.y > 0:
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

	if drawer_panel != null:
		var avail_w := maxf(320.0, vp_size.x - left - right - 24.0)
		var avail_h := maxf(240.0, vp_size.y - top - bottom - (_m()["btn_h"] + 32.0))
		drawer_panel.size.x = minf(float(_m()["drawer_w"]), avail_w)
		var d_scroll := drawer_panel.get_child(0) as ScrollContainer
		if d_scroll != null:
			d_scroll.custom_minimum_size = Vector2(drawer_panel.size.x - 32.0, minf(420.0, avail_h))

func _apply_visibility_state() -> void:
	top_panel.visible = not menu_hidden
	bot_panel.visible = not menu_hidden
	palette_content.visible = not palette_hidden
	btn_palette_toggle.text = "▲" if palette_hidden else "▼"
	floating_hud.visible = menu_hidden
	drawer_layer.visible = drawer_open and not menu_hidden
	_apply_simple_btn_style(btn_drawer_toggle, drawer_open, _m())
	cursor_overlay.queue_redraw()

func _toggle_menu_hidden() -> void:
	_set_menu_hidden(not menu_hidden)

func _set_menu_hidden(hidden: bool) -> void:
	menu_hidden = hidden
	if hidden:
		drawer_open = false
	_apply_visibility_state()
	if hidden:
		_show_toast("Полный экран — нажми «Меню» вверху слева")

func _toggle_palette_hidden() -> void:
	palette_hidden = not palette_hidden
	_apply_visibility_state()

func _toggle_drawer() -> void:
	_set_drawer_open(not drawer_open)

func _set_drawer_open(open: bool) -> void:
	drawer_open = open
	_apply_visibility_state()

func _set_ui_scale_mode(mode: int) -> void:
	ui_scale_mode = clampi(mode, 0, 2)
	_save_settings()
	_rebuild_ui()
	_show_toast("Размер интерфейса: %s" % UI_SCALE_LABELS[ui_scale_mode])

func _cycle_speed() -> void:
	_set_speed_idx((sim_speed_idx + 1) % SPEED_STEPS.size())

func _set_speed_idx(idx: int) -> void:
	sim_speed_idx = clampi(idx, 0, SPEED_STEPS.size() - 1)
	var lbl: String = SPEED_LABELS[sim_speed_idx]
	var m := _m()
	btn_speed.text = lbl
	_apply_simple_btn_style(btn_speed, sim_speed_idx != 3, m)
	floating_btn_speed.text = lbl
	_apply_simple_btn_style(floating_btn_speed, sim_speed_idx != 3, m)
	for k in speed_buttons.keys():
		_apply_simple_btn_style(speed_buttons[k], k == sim_speed_idx, m)
	if sim_speed_idx < 3:
		_show_toast("Замедление: %s" % lbl)
	elif sim_speed_idx > 3:
		_show_toast("Ускорение: %s" % lbl)
	else:
		_show_toast("Обычная скорость: 1x")

func _build_palette(m: Dictionary) -> void:
	for cat_name in CATEGORY_ORDER:
		for item in elements:
			if bool(item.get("visible", true)) and str(item["category"]) == cat_name:
				var eid := int(item["id"])
				var col := Color8(int(item["r"]), int(item["g"]), int(item["b"]))
				var btn := Button.new()
				btn.text = str(item["name"])
				btn.tooltip_text = "%s — %s" % [str(item["name"]), str(item["desc"])]
				btn.focus_mode = Control.FOCUS_NONE
				btn.mouse_filter = Control.MOUSE_FILTER_PASS
				btn.custom_minimum_size = Vector2(m["chip_w"], m["chip_h"])
				btn.add_theme_font_size_override("font_size", m["font"])
				btn.add_theme_color_override("font_color", Color(0.96, 0.97, 1.0))
				btn.add_theme_color_override("font_hover_color", Color(1.0, 1.0, 1.0))
				btn.set_meta("swatch_color", col)
				btn.pressed.connect(func(): _select_element(eid))
				palette_row.add_child(btn)
				elem_buttons[eid] = btn
				elem_categories[eid] = cat_name
				_style_elem_button(btn, col, false, m)

func _set_category(cat: String) -> void:
	active_category = cat
	var m := _m()
	for k in category_buttons.keys():
		_apply_simple_btn_style(category_buttons[k], k == cat, m)
	for eid in elem_buttons.keys():
		var b: Button = elem_buttons[eid]
		b.visible = (cat == "Все" or str(elem_categories[eid]) == cat)

func _style_elem_button(btn: Button, swatch: Color, active: bool, m: Dictionary) -> void:
	var bg := Color(0.18, 0.22, 0.30) if active else Color(0.105, 0.125, 0.17)
	var hover_bg := Color(0.22, 0.26, 0.35)
	var border := Color(1.0, 0.74, 0.24) if active else swatch.darkened(0.08)
	var normal := _make_swatch_style(bg, border, 3 if active else 1, m)
	var hover := _make_swatch_style(hover_bg, swatch.lightened(0.24), 2, m)
	btn.add_theme_stylebox_override("normal", normal)
	btn.add_theme_stylebox_override("hover", hover)
	btn.add_theme_stylebox_override("pressed", normal)

func _make_swatch_style(bg: Color, border: Color, border_w: int, m: Dictionary) -> StyleBoxFlat:
	var sb := StyleBoxFlat.new()
	sb.bg_color = bg
	sb.border_color = border
	sb.border_width_left = m["chip_border"]
	sb.border_width_right = border_w
	sb.border_width_top = border_w
	sb.border_width_bottom = border_w
	sb.set_corner_radius_all(8)
	sb.content_margin_left = 12
	sb.content_margin_right = 12
	sb.content_margin_top = 6
	sb.content_margin_bottom = 6
	return sb

func _style_slider(slider: HSlider, m: Dictionary) -> void:
	var track := StyleBoxFlat.new()
	track.bg_color = Color(0.18, 0.22, 0.30)
	track.set_corner_radius_all(m["track"])
	track.content_margin_top = m["track"] * 0.5
	track.content_margin_bottom = m["track"] * 0.5
	slider.add_theme_stylebox_override("slider", track)

	var fill := StyleBoxFlat.new()
	fill.bg_color = Color(0.42, 0.70, 1.0)
	fill.set_corner_radius_all(m["track"])
	slider.add_theme_stylebox_override("grabber_area", fill)
	slider.add_theme_stylebox_override("grabber_area_highlight", fill)

	var gsz: int = m["grabber"]
	var thumb_tex := _make_round_thumb_texture(gsz, Color(0.95, 0.97, 1.0), Color(0.28, 0.54, 0.90))
	slider.add_theme_icon_override("grabber", thumb_tex)
	slider.add_theme_icon_override("grabber_highlight", thumb_tex)

func _make_round_thumb_texture(size: int, inner: Color, ring: Color) -> ImageTexture:
	var img := Image.create(size, size, false, Image.FORMAT_RGBA8)
	var half := (size - 1) * 0.5
	var r := half
	for y in range(size):
		for x in range(size):
			var dx := x - half
			var dy := y - half
			var dist := sqrt(dx * dx + dy * dy)
			if dist > r:
				img.set_pixel(x, y, Color(0, 0, 0, 0))
			elif dist > r - 2.5:
				img.set_pixel(x, y, ring)
			else:
				img.set_pixel(x, y, inner)
	return ImageTexture.create_from_image(img)

func _make_panel_style(bg: Color, border: Color, top_w: int, bot_w: int) -> StyleBoxFlat:
	var sb := StyleBoxFlat.new()
	sb.bg_color = bg
	sb.border_color = border
	sb.border_width_top = top_w
	sb.border_width_bottom = bot_w
	return sb

func _make_section_label(text: String, m: Dictionary) -> Label:
	var l := Label.new()
	l.text = text
	l.add_theme_font_size_override("font_size", m["font_sm"])
	l.add_theme_color_override("font_color", Color(0.64, 0.76, 0.92))
	return l

func _make_btn(label: String, tip: String, m: Dictionary, in_scroll: bool = false) -> Button:
	var b := Button.new()
	b.text = label
	b.tooltip_text = tip
	b.focus_mode = Control.FOCUS_NONE
	b.mouse_filter = Control.MOUSE_FILTER_PASS if in_scroll else Control.MOUSE_FILTER_STOP
	b.custom_minimum_size = Vector2(0, m["btn_h"])
	b.add_theme_font_size_override("font_size", m["font"])
	_apply_simple_btn_style(b, false, m)
	return b

func _make_toggle_btn(label: String, tip: String, on: bool, m: Dictionary, in_scroll: bool = false) -> Button:
	var b := _make_btn(label, tip, m, in_scroll)
	_apply_simple_btn_style(b, on, m)
	return b

func _apply_simple_btn_style(b: Button, active: bool, m: Dictionary) -> void:
	var bg := Color(0.24, 0.42, 0.66) if active else Color(0.13, 0.155, 0.21)
	var border := Color(0.58, 0.82, 1.0) if active else Color(0.24, 0.30, 0.40)
	_apply_accent_btn_style(b, bg, border, m)
	b.add_theme_color_override("font_color", Color(1.0, 1.0, 1.0) if active else Color(0.90, 0.94, 0.99))

func _apply_accent_btn_style(b: Button, bg: Color, border: Color, m: Dictionary) -> void:
	var sb := StyleBoxFlat.new()
	sb.bg_color = bg
	sb.border_color = border
	sb.set_border_width_all(1)
	sb.set_corner_radius_all(8)
	sb.content_margin_left = m["btn_pad_x"]
	sb.content_margin_right = m["btn_pad_x"]
	sb.content_margin_top = 5
	sb.content_margin_bottom = 5
	var hov := sb.duplicate() as StyleBoxFlat
	hov.bg_color = bg.lightened(0.14)
	b.add_theme_stylebox_override("normal", sb)
	b.add_theme_stylebox_override("hover", hov)
	b.add_theme_stylebox_override("pressed", sb)
	b.add_theme_color_override("font_color", Color(0.96, 0.98, 1.0))

func _make_vsep(m: Dictionary) -> VSeparator:
	var s := VSeparator.new()
	s.custom_minimum_size = Vector2(2, int(m["btn_h"] * 0.65))
	return s

func _select_element(eid: int, switch_to_draw: bool = true) -> void:
	selected_elem = eid
	if switch_to_draw and tool_mode != ToolMode.DRAW:
		_set_tool(ToolMode.DRAW)
	var m := _m()
	for id in elem_buttons.keys():
		var b: Button = elem_buttons[id]
		var col: Color = b.get_meta("swatch_color")
		_style_elem_button(b, col, id == eid, m)
	if elem_by_id.has(eid):
		var info: Dictionary = elem_by_id[eid]
		lbl_selected.text = "%s — %s" % [str(info["name"]), str(info["desc"])]
	cursor_overlay.queue_redraw()

func _set_tool(mode: int) -> void:
	tool_mode = mode
	var m := _m()
	_apply_simple_btn_style(btn_tool_draw, mode == ToolMode.DRAW, m)
	_apply_simple_btn_style(btn_tool_erase, mode == ToolMode.ERASE, m)
	_apply_simple_btn_style(btn_tool_ignite, mode == ToolMode.IGNITE, m)
	_apply_simple_btn_style(btn_tool_explode, mode == ToolMode.EXPLODE, m)
	_apply_simple_btn_style(btn_tool_pick, mode == ToolMode.PICK, m)
	cursor_overlay.queue_redraw()

func _toggle_pause() -> void:
	paused = not paused
	var lbl := "Пуск" if paused else "Пауза"
	var m := _m()
	btn_pause.text = lbl
	_apply_simple_btn_style(btn_pause, paused, m)
	btn_drawer_pause.text = lbl
	_apply_simple_btn_style(btn_drawer_pause, paused, m)
	floating_btn_pause.text = lbl
	_apply_simple_btn_style(floating_btn_pause, paused, m)
	_show_toast("Пауза" if paused else "Симуляция продолжена")

func _step_once() -> void:
	if not paused:
		_toggle_pause()
	sim.step(1)
	_refresh_canvas()

func _toggle_gravity() -> void:
	var next: bool = not sim.get_gravity()
	sim.set_gravity(next)
	_apply_simple_btn_style(btn_gravity, next, _m())
	_show_toast("Гравитация ВКЛ" if next else "Невесомость ВКЛ")

func _toggle_heat() -> void:
	heat_view = not heat_view
	_apply_simple_btn_style(btn_heat, heat_view, _m())
	_show_toast("Тепловизор ВКЛ" if heat_view else "Обычный вид")

func _toggle_replace() -> void:
	replace_mode = not replace_mode
	_apply_simple_btn_style(btn_replace, replace_mode, _m())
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
		if preset_id == "kettle":
			_show_toast("Чайник: жар идёт через металл, вода кипит и пускает пар!")
		else:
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
		_show_toast("Сначала нажми «Сохранить»")

func _show_toast(msg: String) -> void:
	toast_text_cache = msg
	lbl_toast.text = msg
	lbl_toast.modulate.a = 1.0
	toast_timer = 2.8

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
	inspect_grid_pos = gp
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
				var tmp := int(round(sim.get_temp_at(gp.x, gp.y)))
				_show_toast("Выбран: %s (%d°C)" % [str(elem_by_id[id]["name"]), tmp])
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
			KEY_S: _cycle_speed()
			KEY_H: _toggle_menu_hidden()
			KEY_TAB: _toggle_palette_hidden()
			KEY_G: _toggle_gravity()
			KEY_T: _toggle_heat()
			KEY_R: _toggle_replace()
			KEY_B: _toggle_shape()
			KEY_D: _set_tool(ToolMode.DRAW)
			KEY_E: _set_tool(ToolMode.IGNITE)
			KEY_X: _set_tool(ToolMode.EXPLODE)
			KEY_Q: _pick_hovered()
			KEY_C: _load_preset("clear", "Очистить")
			KEY_1: _load_preset("bunker", "Бункер")
			KEY_2: _load_preset("lab", "Лаб")
			KEY_3: _load_preset("volcano", "Вулкан")
			KEY_4: _load_preset("circuit", "Схема")
			KEY_5: _load_preset("kettle", "Чайник")
			KEY_F5: _save_snap()
			KEY_F9: _load_snap()
			KEY_BRACKETLEFT: slider_brush.value = maxf(0.0, slider_brush.value - 1.0)
			KEY_BRACKETRIGHT: slider_brush.value = minf(20.0, slider_brush.value + 1.0)

func _on_canvas_gui_input(event: InputEvent) -> void:
	if drawer_open:
		return

	# Multi-touch support for Android!
	if event is InputEventScreenTouch:
		var local: Vector2 = event.position
		var gp := _screen_to_grid(local)
		if event.pressed:
			touch_last_pos[event.index] = gp
			hover_grid_pos = gp
			inspect_grid_pos = gp
			mouse_in_canvas = false
			_apply_tool_at(gp, Vector2i(-1, -1), false)
		else:
			touch_last_pos.erase(event.index)
		accept_event()
		return

	if event is InputEventScreenDrag:
		var gp := _screen_to_grid(event.position)
		hover_grid_pos = gp
		inspect_grid_pos = gp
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
			slider_brush.value = minf(20.0, slider_brush.value + 1.0)
			accept_event()
			return
		elif event.button_index == MOUSE_BUTTON_WHEEL_DOWN and event.pressed:
			slider_brush.value = maxf(0.0, slider_brush.value - 1.0)
			accept_event()
			return

		if event.button_index == MOUSE_BUTTON_MIDDLE and event.pressed:
			hover_grid_pos = gp
			inspect_grid_pos = gp
			_pick_hovered()
			accept_event()
			return

		if event.button_index == MOUSE_BUTTON_LEFT:
			if event.pressed and gp.x >= 0:
				inspect_grid_pos = gp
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
		if gp.x >= 0:
			inspect_grid_pos = gp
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
	var gp := hover_grid_pos if hover_grid_pos.x >= 0 else inspect_grid_pos
	if gp.x < 0:
		return
	var id: int = sim.get_element_at(gp.x, gp.y)
	if id >= 0 and elem_by_id.has(id):
		_select_element(id)
		var tmp := int(round(sim.get_temp_at(gp.x, gp.y)))
		_show_toast("Выбран: %s (%d°C)" % [str(elem_by_id[id]["name"]), tmp])

func _process(delta: float) -> void:
	var dt := minf(delta, 0.05)

	if toast_timer > 0.0:
		toast_timer -= dt
		if toast_timer < 0.7:
			lbl_toast.modulate.a = maxf(0.0, toast_timer / 0.7)
		if toast_timer <= 0.0:
			lbl_toast.text = ""
			toast_text_cache = ""

	# Continuous pouring when holding finger/mouse still
	if tool_mode != ToolMode.EXPLODE and tool_mode != ToolMode.PICK and not drawer_open:
		for idx in touch_last_pos.keys():
			var tp: Vector2i = touch_last_pos[idx]
			_apply_tool_at(tp, tp, false)
		if drawing and not line_mode and hover_grid_pos.x >= 0:
			_apply_tool_at(hover_grid_pos, hover_grid_pos, erasing)

	# Accumulator-driven time speed (supports bullet-time 0.1x up to 2x!)
	if not paused:
		var speed: float = SPEED_STEPS[sim_speed_idx]
		sim_accum += dt * speed * BASE_STEP_HZ
		var steps := mini(int(floor(sim_accum)), 4)
		if steps > 0:
			sim_accum -= float(steps)
			sim.step(steps)
	else:
		sim_accum = 0.0

	_refresh_canvas()

	var shake: float = sim.get_shake()
	if shake > prev_shake + 1.2:
		_trigger_haptic(24)
	prev_shake = shake
	if shake > 0.05:
		canvas_rect.position = Vector2(rng.randf_range(-shake, shake), rng.randf_range(-shake, shake))
	else:
		canvas_rect.position = Vector2.ZERO

	var inspect_text := ""
	var inspect_hot := false
	var gp := hover_grid_pos if hover_grid_pos.x >= 0 else inspect_grid_pos
	if gp.x >= 0:
		var hid: int = sim.get_element_at(gp.x, gp.y)
		var htemp: float = sim.get_temp_at(gp.x, gp.y)
		var hname: String = str(elem_by_id[hid]["name"]) if elem_by_id.has(hid) else "?"
		inspect_text = "%s %d°C  |  " % [hname, int(round(htemp))]
		inspect_hot = htemp >= 90.0

	var status_str := "%s%d FPS" % [inspect_text, Engine.get_frames_per_second()]
	var full_status := "%s%d кл. | %d FPS" % [inspect_text, sim.get_active_count(), Engine.get_frames_per_second()]
	lbl_status.text = status_str if is_android else full_status
	floating_lbl_status.text = status_str
	var status_col := Color(1.0, 0.72, 0.30) if inspect_hot else Color(0.84, 0.90, 0.98)
	lbl_status.add_theme_color_override("font_color", status_col)
	floating_lbl_status.add_theme_color_override("font_color", status_col)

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
