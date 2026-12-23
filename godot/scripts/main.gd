extends Control

var sim_width: int = 320
var sim_height: int = 180
const SETTINGS_PATH := "user://settings.cfg"
const MAPS_DIR := "user://maps"

enum ToolMode { DRAW, LINE, RECT, FILL, ERASE, IGNITE, EXPLODE, PICK, PAN }

const SPEED_STEPS := [0.1, 0.25, 0.5, 1.0, 2.0]
const SPEED_LABELS := ["0.1x", "0.25x", "0.5x", "1x", "2x"]
const UI_SCALE_LABELS := ["M", "L", "XL"]
const LOGIC_DIR_LABELS := ["►", "▼", "◄", "▲"]
const MAP_SIZES := [Vector2i(240, 135), Vector2i(320, 180), Vector2i(420, 236), Vector2i(480, 270)]
const BORDER_LABELS := ["Стены", "Слив", "Петля"]
const GRAV_LABELS := ["Вверх ↑", "Нет 0", "Вниз ↓"]

const CATEGORY_TABS := ["Все", "Взрывчатка", "Металлы", "Логика", "Твёрдые", "Жидкости", "Сыпучие", "Огонь/Ток", "Особые"]
const CATEGORY_ORDER := ["Взрывчатка", "Металлы", "Логика", "Твёрдые", "Жидкости", "Сыпучие", "Огонь/Ток", "Особые"]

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
var tool_buttons: Dictionary = {}

# Persistent / shared UI state
var active_category: String = "Все"
var selected_elem: int = 7 # Порох по умолчанию
var brush_radius: int = 5
var brush_shape: int = 0 # 0 = circle, 1 = square
var rect_filled: bool = false
var replace_mode: bool = false
var heat_view: bool = false
var show_grid: bool = true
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

# Camera zoom & pan state (1x..8x!)
var cam_zoom: float = 1.0
var cam_center: Vector2 = Vector2(160.0, 90.0)
var logic_dir: int = 0
var border_mode: int = 0
var grav_dir: int = 1
var ambient_temp: float = 22.0
var size_buttons: Dictionary = {}
var border_buttons: Dictionary = {}
var grav_buttons: Dictionary = {}
var btn_logic_dir: Button
var lbl_ambient: Label
var slider_ambient: HSlider
const MIN_ZOOM := 1.0
const MAX_ZOOM := 8.0

# Desktop pointer state
var drawing: bool = false
var erasing: bool = false
var panning_mouse: bool = false
var pan_last_pos: Vector2 = Vector2.ZERO
var shape_dragging: bool = false
var shape_start: Vector2i = Vector2i(-1, -1)
var shape_end: Vector2i = Vector2i(-1, -1)
var last_grid_pos: Vector2i = Vector2i(-1, -1)
var hover_grid_pos: Vector2i = Vector2i(-1, -1)
var inspect_grid_pos: Vector2i = Vector2i(-1, -1)
var mouse_in_canvas: bool = false

# Multi-touch & pinch-zoom state (Android)
var active_touches: Dictionary = {} # touch_index -> canvas_holder local Vector2
var touch_last_grid: Dictionary = {} # touch_index -> Vector2i
var pinch_active: bool = false
var pinch_prev_dist: float = 0.0
var pinch_prev_mid: Vector2 = Vector2.ZERO
var touch_shape_id: int = -1
var touch_pan_id: int = -1
var touch_pan_last: Vector2 = Vector2.ZERO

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
var floating_btn_zoom: Button
var floating_btn_pause: Button
var btn_palette_toggle: Button
var btn_drawer_toggle: Button

var canvas_holder: Control
var canvas_rect: TextureRect
var cursor_overlay: Control

var btn_undo: Button
var btn_drawer_undo: Button
var btn_drawer_redo: Button
var btn_zoom_reset: Button
var btn_pause: Button
var btn_drawer_pause: Button
var btn_speed: Button
var btn_gravity: Button
var btn_heat: Button
var btn_replace: Button
var btn_rect_fill: Button
var btn_grid: Button
var btn_shape: Button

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
	sim.init_world(sim_width, sim_height)
	sim.set_border_mode(border_mode)
	sim.set_gravity_dir(grav_dir)
	sim.set_ambient_temp(ambient_temp)
	sim.set_logic_dir(logic_dir)

	var raw_json: String = sim.get_elements_json()
	var parsed = JSON.parse_string(raw_json)
	if parsed is Array:
		elements = parsed
		for item in elements:
			elem_by_id[int(item["id"])] = item

	var bytes: PackedByteArray = sim.render_rgba(false)
	image = Image.create_from_data(sim_width, sim_height, false, Image.FORMAT_RGBA8, bytes)
	texture = ImageTexture.create_from_image(image)

	_rebuild_ui()
	get_viewport().size_changed.connect(_on_viewport_resized)

	sim.load_preset("bunker")
	_select_element(selected_elem)
	_refresh_canvas()
	_show_toast("Новое: Сплавы металлов, Логика (И/ИЛИ/НЕ/XOR) и Настройка карты в «Ещё»!")

func _on_viewport_resized() -> void:
	_apply_safe_area()
	_update_canvas_transform()

func _load_settings() -> void:
	var cfg := ConfigFile.new()
	if cfg.load(SETTINGS_PATH) == OK:
		ui_scale_mode = clampi(int(cfg.get_value("ui", "scale_mode", ui_scale_mode)), 0, 2)
		show_grid = bool(cfg.get_value("ui", "show_grid", true))

func _save_settings() -> void:
	var cfg := ConfigFile.new()
	cfg.set_value("ui", "scale_mode", ui_scale_mode)
	cfg.set_value("ui", "show_grid", show_grid)
	cfg.save(SETTINGS_PATH)

func _m() -> Dictionary:
	match ui_scale_mode:
		0: # M (desktop / compact)
			return {
				"font": 13, "font_sm": 12, "font_title": 15, "font_toast": 15,
				"btn_h": 36, "btn_sq": 36, "tab_h": 32,
				"chip_w": 82, "chip_h": 40,
				"pad_x": 10, "pad_y": 5, "sep": 6,
				"slider_w": 110, "slider_h": 28, "grabber": 20, "track": 6,
				"bar_pad": 5, "drawer_w": 560, "btn_pad_x": 11,
				"float_pad": 10, "chip_border": 7,
			}
		2: # XL (maximum comfort)
			return {
				"font": 21, "font_sm": 17, "font_title": 22, "font_toast": 20,
				"btn_h": 62, "btn_sq": 62, "tab_h": 50,
				"chip_w": 126, "chip_h": 64,
				"pad_x": 12, "pad_y": 7, "sep": 8,
				"slider_w": 165, "slider_h": 48, "grabber": 34, "track": 10,
				"bar_pad": 7, "drawer_w": 780, "btn_pad_x": 15,
				"float_pad": 14, "chip_border": 10,
			}
		_: # L (default on Android!)
			return {
				"font": 17, "font_sm": 15, "font_title": 19, "font_toast": 18,
				"btn_h": 52, "btn_sq": 52, "tab_h": 44,
				"chip_w": 108, "chip_h": 54,
				"pad_x": 10, "pad_y": 6, "sep": 7,
				"slider_w": 140, "slider_h": 42, "grabber": 28, "track": 8,
				"bar_pad": 6, "drawer_w": 680, "btn_pad_x": 13,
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
	tool_buttons.clear()

	var m: Dictionary = _m()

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

	# --- TOP BAR ---
	top_panel = PanelContainer.new()
	top_panel.add_theme_stylebox_override("panel", _make_panel_style(Color(0.08, 0.098, 0.135), Color(0.20, 0.25, 0.34), 0, 1))
	root_vbox.add_child(top_panel)

	var top_outer_margin := MarginContainer.new()
	top_outer_margin.add_theme_constant_override("margin_left", int(m["pad_x"]))
	top_outer_margin.add_theme_constant_override("margin_right", int(m["pad_x"]))
	top_outer_margin.add_theme_constant_override("margin_top", int(m["bar_pad"]))
	top_outer_margin.add_theme_constant_override("margin_bottom", int(m["bar_pad"]))
	top_panel.add_child(top_outer_margin)

	var top_outer := HBoxContainer.new()
	top_outer.add_theme_constant_override("separation", int(m["sep"]))
	top_outer_margin.add_child(top_outer)

	# Pinned left controls
	var btn_hide := _make_btn("Скрыть", "Скрыть меню для полного экрана [H]", m)
	btn_hide.pressed.connect(_toggle_menu_hidden)
	_apply_accent_btn_style(btn_hide, Color(0.16, 0.20, 0.28), Color(0.35, 0.44, 0.58), m)
	top_outer.add_child(btn_hide)

	btn_drawer_toggle = _make_toggle_btn("Ещё", "Сцены, время, физика и размер UI", drawer_open, m)
	btn_drawer_toggle.pressed.connect(_toggle_drawer)
	top_outer.add_child(btn_drawer_toggle)

	btn_undo = _make_btn("Назад", "Отменить последнее действие [Ctrl+Z]", m)
	btn_undo.pressed.connect(_do_undo)
	top_outer.add_child(btn_undo)

	top_outer.add_child(_make_vsep(m))

	# Swipeable middle strip: drawing/shape/zoom tools + brush size
	var top_scroll := ScrollContainer.new()
	top_scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	top_scroll.vertical_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	top_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_AUTO
	top_scroll.custom_minimum_size = Vector2(0, int(m["btn_h"]) + 2)
	top_outer.add_child(top_scroll)

	var top_bar := HBoxContainer.new()
	top_bar.add_theme_constant_override("separation", int(m["sep"]))
	top_bar.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	top_scroll.add_child(top_bar)

	for td in [
		[ToolMode.DRAW, "Кисть", "Рисовать [D]"],
		[ToolMode.LINE, "Линия", "Прямая линия [L]"],
		[ToolMode.RECT, "Рамка", "Коробка / стена [K]"],
		[ToolMode.FILL, "Заливка", "Залить замкнутую область [F]"],
		[ToolMode.ERASE, "Ластик", "Стирать материалы"],
		[ToolMode.IGNITE, "Огонь", "Поджечь / нагреть / искра [E]"],
		[ToolMode.EXPLODE, "Взрыв", "Нажми для взрыва [X]"],
		[ToolMode.PICK, "Пипетка", "Взять материал [Q]"],
		[ToolMode.PAN, "Обзор", "Двигать камеру одним пальцем [V]"],
	]:
		var t_mode: int = int(td[0])
		var tb := _make_toggle_btn(str(td[1]), str(td[2]), tool_mode == t_mode, m, true)
		tb.pressed.connect(func(): _set_tool(t_mode))
		top_bar.add_child(tb)
		tool_buttons[t_mode] = tb

	top_bar.add_child(_make_vsep(m))

	btn_shape = _make_btn("●" if brush_shape == 0 else "■", "Форма кисти: круг / квадрат [B]", m, true)
	btn_shape.custom_minimum_size = Vector2(int(m["btn_sq"]), int(m["btn_h"]))
	btn_shape.pressed.connect(_toggle_shape)
	top_bar.add_child(btn_shape)

	var btn_minus := _make_btn("−", "Уменьшить кисть", m, true)
	btn_minus.custom_minimum_size = Vector2(int(m["btn_sq"]), int(m["btn_h"]))
	btn_minus.pressed.connect(func(): slider_brush.value = maxf(0.0, slider_brush.value - 1.0))
	top_bar.add_child(btn_minus)

	slider_brush = HSlider.new()
	slider_brush.min_value = 0
	slider_brush.max_value = 20
	slider_brush.step = 1
	slider_brush.value = brush_radius
	slider_brush.custom_minimum_size = Vector2(int(m["slider_w"]), int(m["slider_h"]))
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
	btn_plus.custom_minimum_size = Vector2(int(m["btn_sq"]), int(m["btn_h"]))
	btn_plus.pressed.connect(func(): slider_brush.value = minf(20.0, slider_brush.value + 1.0))
	top_bar.add_child(btn_plus)

	lbl_brush = Label.new()
	lbl_brush.text = "R%d" % brush_radius
	lbl_brush.custom_minimum_size = Vector2(58 if ui_scale_mode == 2 else (48 if ui_scale_mode == 1 else 36), 0)
	lbl_brush.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	lbl_brush.add_theme_color_override("font_color", Color(0.90, 0.94, 1.0))
	lbl_brush.add_theme_font_size_override("font_size", int(m["font"]))
	top_bar.add_child(lbl_brush)

	# Pinned right controls: zoom reset (only when zoomed!), speed cycle, pause
	top_outer.add_child(_make_vsep(m))

	btn_zoom_reset = _make_toggle_btn("%.1fx" % cam_zoom, "Сбросить зум [0]", true, m)
	btn_zoom_reset.pressed.connect(_reset_zoom)
	_apply_accent_btn_style(btn_zoom_reset, Color(0.28, 0.36, 0.16), Color(0.72, 0.90, 0.38), m)
	top_outer.add_child(btn_zoom_reset)

	btn_speed = _make_toggle_btn(str(SPEED_LABELS[sim_speed_idx]), "Скорость времени (0.1x — 2x) [S]", sim_speed_idx != 3, m)
	btn_speed.pressed.connect(_cycle_speed)
	top_outer.add_child(btn_speed)

	btn_pause = _make_toggle_btn("Пуск" if paused else "Пауза", "Пауза / Продолжить [Space]", paused, m)
	btn_pause.pressed.connect(_toggle_pause)
	top_outer.add_child(btn_pause)

	# --- CENTER CANVAS (supports smooth pinch-zoom & pan!) ---
	canvas_holder = Control.new()
	canvas_holder.size_flags_vertical = Control.SIZE_EXPAND_FILL
	canvas_holder.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	canvas_holder.clip_contents = true
	canvas_holder.mouse_filter = Control.MOUSE_FILTER_STOP
	canvas_holder.mouse_entered.connect(func(): mouse_in_canvas = true)
	canvas_holder.mouse_exited.connect(func():
		mouse_in_canvas = false
		cursor_overlay.queue_redraw()
	)
	canvas_holder.gui_input.connect(_on_canvas_gui_input)
	canvas_holder.resized.connect(_update_canvas_transform)
	root_vbox.add_child(canvas_holder)

	canvas_rect = TextureRect.new()
	canvas_rect.texture = texture
	canvas_rect.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	canvas_rect.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	canvas_rect.stretch_mode = TextureRect.STRETCH_SCALE
	canvas_rect.mouse_filter = Control.MOUSE_FILTER_IGNORE
	canvas_holder.add_child(canvas_rect)

	cursor_overlay = Control.new()
	cursor_overlay.set_anchors_preset(Control.PRESET_FULL_RECT)
	cursor_overlay.mouse_filter = Control.MOUSE_FILTER_IGNORE
	cursor_overlay.draw.connect(_draw_cursor_overlay)
	canvas_holder.add_child(cursor_overlay)

	# Floating toast message
	lbl_toast = Label.new()
	lbl_toast.set_anchors_preset(Control.PRESET_TOP_WIDE)
	lbl_toast.offset_top = 12
	lbl_toast.offset_left = 20
	lbl_toast.offset_right = -20
	lbl_toast.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	lbl_toast.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	lbl_toast.add_theme_font_size_override("font_size", int(m["font_toast"]))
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
	bot_margin.add_theme_constant_override("margin_left", int(m["pad_x"]))
	bot_margin.add_theme_constant_override("margin_right", int(m["pad_x"]))
	bot_margin.add_theme_constant_override("margin_top", int(m["bar_pad"]))
	bot_margin.add_theme_constant_override("margin_bottom", int(m["pad_y"]))
	bot_panel.add_child(bot_margin)

	var bot_vbox := VBoxContainer.new()
	bot_vbox.add_theme_constant_override("separation", int(m["sep"]))
	bot_margin.add_child(bot_vbox)

	var tabs_outer := HBoxContainer.new()
	tabs_outer.add_theme_constant_override("separation", int(m["sep"]))
	bot_vbox.add_child(tabs_outer)

	btn_palette_toggle = _make_btn("▲" if palette_hidden else "▼", "Свернуть / развернуть палитру [Tab]", m)
	btn_palette_toggle.custom_minimum_size = Vector2(int(m["btn_sq"]), int(m["tab_h"]))
	btn_palette_toggle.pressed.connect(_toggle_palette_hidden)
	tabs_outer.add_child(btn_palette_toggle)

	var tabs_scroll := ScrollContainer.new()
	tabs_scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	tabs_scroll.vertical_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	tabs_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_AUTO
	tabs_scroll.custom_minimum_size = Vector2(0, int(m["tab_h"]) + 2)
	tabs_outer.add_child(tabs_scroll)

	var tabs_row := HBoxContainer.new()
	tabs_row.add_theme_constant_override("separation", int(m["sep"]))
	tabs_row.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	tabs_scroll.add_child(tabs_row)

	for cat in CATEGORY_TABS:
		var cat_name: String = str(cat)
		var tb := _make_toggle_btn(cat_name, "", cat_name == active_category, m, true)
		tb.custom_minimum_size = Vector2(0, int(m["tab_h"]))
		tb.add_theme_font_size_override("font_size", int(m["font_sm"]))
		tb.pressed.connect(func():
			if palette_hidden:
				_toggle_palette_hidden()
			_set_category(cat_name)
		)
		tabs_row.add_child(tb)
		category_buttons[cat_name] = tb

	btn_logic_dir = _make_btn("Вых: %s" % str(LOGIC_DIR_LABELS[logic_dir]), "Направление выхода логических нод [O]", m)
	btn_logic_dir.custom_minimum_size = Vector2(0, int(m["tab_h"]))
	btn_logic_dir.add_theme_font_size_override("font_size", int(m["font_sm"]))
	btn_logic_dir.pressed.connect(_cycle_logic_dir)
	tabs_outer.add_child(btn_logic_dir)

	lbl_status = Label.new()
	lbl_status.add_theme_font_size_override("font_size", int(m["font_sm"]))
	lbl_status.add_theme_color_override("font_color", Color(0.78, 0.86, 0.96))
	lbl_status.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	lbl_status.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
	tabs_outer.add_child(lbl_status)

	palette_content = VBoxContainer.new()
	palette_content.add_theme_constant_override("separation", 4)
	bot_vbox.add_child(palette_content)

	var scroll := ScrollContainer.new()
	scroll.vertical_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_AUTO
	scroll.custom_minimum_size = Vector2(0, int(m["chip_h"]) + 4)
	palette_content.add_child(scroll)

	palette_row = HBoxContainer.new()
	palette_row.add_theme_constant_override("separation", int(m["sep"]))
	palette_row.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	scroll.add_child(palette_row)

	lbl_selected = Label.new()
	lbl_selected.add_theme_font_size_override("font_size", int(m["font_sm"]))
	lbl_selected.add_theme_color_override("font_color", Color(0.84, 0.90, 0.98))
	lbl_selected.clip_text = true
	palette_content.add_child(lbl_selected)

	_build_palette(m)
	_build_drawer(m)
	_build_floating_hud(m)

	_set_category(active_category)
	_select_element(selected_elem, false)
	_update_zoom_ui()
	_update_undo_ui()
	_apply_visibility_state()
	_apply_safe_area()
	call_deferred("_update_canvas_transform")

func _build_drawer(m: Dictionary) -> void:
	drawer_layer = Control.new()
	drawer_layer.set_anchors_preset(Control.PRESET_FULL_RECT)
	drawer_layer.mouse_filter = Control.MOUSE_FILTER_IGNORE
	safe_margin.add_child(drawer_layer)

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
	d_style.content_margin_left = int(m["pad_x"]) + 6
	d_style.content_margin_right = int(m["pad_x"]) + 6
	d_style.content_margin_top = int(m["pad_y"]) + 6
	d_style.content_margin_bottom = int(m["pad_y"]) + 6
	drawer_panel.add_theme_stylebox_override("panel", d_style)
	drawer_panel.custom_minimum_size = Vector2(int(m["drawer_w"]), 0)
	drawer_panel.position = Vector2(int(m["pad_x"]), int(m["btn_h"]) + int(m["bar_pad"]) * 2 + 8)
	drawer_panel.mouse_filter = Control.MOUSE_FILTER_STOP
	drawer_layer.add_child(drawer_panel)

	var d_scroll := ScrollContainer.new()
	d_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	d_scroll.vertical_scroll_mode = ScrollContainer.SCROLL_MODE_AUTO
	d_scroll.custom_minimum_size = Vector2(int(m["drawer_w"]) - 24, 0)
	drawer_panel.add_child(d_scroll)

	var dv := VBoxContainer.new()
	dv.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	dv.add_theme_constant_override("separation", int(m["sep"]) + 2)
	d_scroll.add_child(dv)

	# Header
	var hdr := HBoxContainer.new()
	hdr.add_theme_constant_override("separation", int(m["sep"]))
	dv.add_child(hdr)

	var title := Label.new()
	title.text = "PIXELBOOM — Меню"
	title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	title.add_theme_font_size_override("font_size", int(m["font_title"]))
	title.add_theme_color_override("font_color", Color(1.0, 0.72, 0.28))
	hdr.add_child(title)

	var btn_close := _make_btn("Закрыть", "", m)
	btn_close.pressed.connect(func(): _set_drawer_open(false))
	hdr.add_child(btn_close)

	# Time speed
	dv.add_child(_make_section_label("Скорость времени", m))
	var row_speed := HFlowContainer.new()
	row_speed.add_theme_constant_override("h_separation", int(m["sep"]))
	row_speed.add_theme_constant_override("v_separation", int(m["sep"]))
	dv.add_child(row_speed)

	for i in range(SPEED_STEPS.size()):
		var idx: int = i
		var sb := _make_toggle_btn(str(SPEED_LABELS[idx]), "", idx == sim_speed_idx, m)
		sb.pressed.connect(func(): _set_speed_idx(idx))
		row_speed.add_child(sb)
		speed_buttons[idx] = sb

	btn_drawer_pause = _make_toggle_btn("Пуск" if paused else "Пауза", "", paused, m)
	btn_drawer_pause.pressed.connect(_toggle_pause)
	row_speed.add_child(btn_drawer_pause)

	var btn_step := _make_btn("Шаг", "Один шаг [.]", m)
	btn_step.pressed.connect(_step_once)
	row_speed.add_child(btn_step)

	# Physics, drawing & zoom
	dv.add_child(_make_section_label("Физика, рамка и камера", m))
	var row_phys := HFlowContainer.new()
	row_phys.add_theme_constant_override("h_separation", int(m["sep"]))
	row_phys.add_theme_constant_override("v_separation", int(m["sep"]))
	dv.add_child(row_phys)

	btn_gravity = _make_toggle_btn("Гравитация", "Вкл/выкл гравитацию [G]", sim.get_gravity(), m)
	btn_gravity.pressed.connect(_toggle_gravity)
	row_phys.add_child(btn_gravity)

	btn_heat = _make_toggle_btn("Тепловизор", "Показать температуру [T]", heat_view, m)
	btn_heat.pressed.connect(_toggle_heat)
	row_phys.add_child(btn_heat)

	btn_replace = _make_toggle_btn("Замена", "Перезаписывать клетки [R]", replace_mode, m)
	btn_replace.pressed.connect(_toggle_replace)
	row_phys.add_child(btn_replace)

	btn_rect_fill = _make_toggle_btn("Рамка: залита" if rect_filled else "Рамка: полая", "Тип фигуры Рамка", rect_filled, m)
	btn_rect_fill.pressed.connect(_toggle_rect_fill)
	row_phys.add_child(btn_rect_fill)

	btn_grid = _make_toggle_btn("Сетка в зуме", "Пиксельная сетка при зуме >= 3x", show_grid, m)
	btn_grid.pressed.connect(_toggle_grid)
	row_phys.add_child(btn_grid)

	var btn_zreset := _make_btn("Зум 1x", "Сбросить приближение [0]", m)
	btn_zreset.pressed.connect(func():
		_reset_zoom()
		_set_drawer_open(false)
	)
	row_phys.add_child(btn_zreset)

	# Presets
	dv.add_child(_make_section_label("Сцены", m))
	var row_presets := HFlowContainer.new()
	row_presets.add_theme_constant_override("h_separation", int(m["sep"]))
	row_presets.add_theme_constant_override("v_separation", int(m["sep"]))
	dv.add_child(row_presets)

	for p in [
		["Литейня", "foundry", "Плавление и сплавы: Бронза, Латунь, Сталь, Электрум [9]"],
		["Логика", "logic", "Тумблеры, И/ИЛИ/НЕ/XOR, Диод, Триггер, Лампы [N]"],
		["Салют", "fireworks", "Батарея, цветные ракеты и финал TNT [6]"],
		["Чайник", "kettle", "Металлический чайник на углях — кипение и пар! [5]"],
		["Бункер", "bunker", "Бункер с порохом, C4, нитро и фитилём [1]"],
		["Погода", "weather", "Грозовые тучи, дождь, молния в TNT, ртуть [7]"],
		["Азот", "cryo", "Жидкий азот -196°C, лава и опреснитель рассола [8]"],
		["Лаб", "lab", "Кислота в стекле, нефть, термит, клон [2]"],
		["Вулкан", "volcano", "Вулкан с лавой, озером и льдом [3]"],
		["Схема", "circuit", "Металлический провод и цепная детонация [4]"],
		["Очистить", "clear", "Очистить поле [C]"],
	]:
		var preset_id: String = str(p[1])
		var preset_lbl: String = str(p[0])
		var b := _make_btn(preset_lbl, str(p[2]), m)
		if preset_id == "foundry":
			_apply_accent_btn_style(b, Color(0.38, 0.24, 0.08), Color(0.96, 0.68, 0.24), m)
		elif preset_id == "logic":
			_apply_accent_btn_style(b, Color(0.12, 0.24, 0.44), Color(0.36, 0.84, 1.0), m)
		elif preset_id == "fireworks":
			_apply_accent_btn_style(b, Color(0.36, 0.14, 0.30), Color(0.92, 0.42, 0.72), m)
		elif preset_id == "kettle" or preset_id == "cryo":
			_apply_accent_btn_style(b, Color(0.14, 0.28, 0.44), Color(0.42, 0.78, 1.0), m)
		elif preset_id == "clear":
			_apply_accent_btn_style(b, Color(0.32, 0.14, 0.16), Color(0.75, 0.35, 0.38), m)
		b.pressed.connect(func():
			_load_preset(preset_id, preset_lbl)
			_set_drawer_open(false)
		)
		row_presets.add_child(b)

	# --- Custom Map Configuration ---
	dv.add_child(_make_section_label("Настройка карты: размер, края, гравитация", m))
	size_buttons.clear()
	border_buttons.clear()
	grav_buttons.clear()

	var row_sizes := HFlowContainer.new()
	row_sizes.add_theme_constant_override("h_separation", int(m["sep"]))
	row_sizes.add_theme_constant_override("v_separation", int(m["sep"]))
	dv.add_child(row_sizes)
	for sz in MAP_SIZES:
		var s: Vector2i = sz
		var key := "%dx%d" % [s.x, s.y]
		var sb := _make_toggle_btn(key, "Размер сетки карты", s.x == sim_width and s.y == sim_height, m)
		sb.pressed.connect(func(): _change_map_size(s.x, s.y))
		row_sizes.add_child(sb)
		size_buttons[key] = sb

	var row_world := HFlowContainer.new()
	row_world.add_theme_constant_override("h_separation", int(m["sep"]))
	row_world.add_theme_constant_override("v_separation", int(m["sep"]))
	dv.add_child(row_world)
	for bi in range(BORDER_LABELS.size()):
		var b_idx: int = bi
		var bb := _make_toggle_btn(str(BORDER_LABELS[b_idx]), "Поведение границ карты", b_idx == border_mode, m)
		bb.pressed.connect(func(): _set_border_mode(b_idx))
		row_world.add_child(bb)
		border_buttons[b_idx] = bb

	for gi in range(3):
		var g_dir: int = gi - 1 # -1=Up, 0=Zero, 1=Down
		var gb := _make_toggle_btn(str(GRAV_LABELS[gi]), "Направление гравитации", g_dir == grav_dir, m)
		gb.pressed.connect(func(): _set_gravity_dir(g_dir))
		row_world.add_child(gb)
		grav_buttons[g_dir] = gb

	var amb_row := HBoxContainer.new()
	amb_row.add_theme_constant_override("separation", int(m["sep"]))
	dv.add_child(amb_row)

	lbl_ambient = Label.new()
	lbl_ambient.text = "Среда: %d°C" % int(round(ambient_temp))
	lbl_ambient.custom_minimum_size = Vector2(96, 0)
	lbl_ambient.add_theme_font_size_override("font_size", int(m["font_sm"]))
	lbl_ambient.add_theme_color_override("font_color", Color(0.86, 0.92, 1.0))
	amb_row.add_child(lbl_ambient)

	slider_ambient = HSlider.new()
	slider_ambient.min_value = -100.0
	slider_ambient.max_value = 150.0
	slider_ambient.step = 5.0
	slider_ambient.value = ambient_temp
	slider_ambient.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	slider_ambient.custom_minimum_size = Vector2(120, int(m["btn_h"]))
	_style_slider(slider_ambient, m)
	slider_ambient.value_changed.connect(func(v: float):
		ambient_temp = v
		sim.set_ambient_temp(v)
		lbl_ambient.text = "Среда: %d°C" % int(round(v))
	)
	amb_row.add_child(slider_ambient)

	var btn_amb_reset := _make_btn("22°C", "Сбросить температуру среды", m)
	btn_amb_reset.pressed.connect(func(): slider_ambient.value = 22.0)
	amb_row.add_child(btn_amb_reset)

	dv.add_child(_make_section_label("Генератор и слоты сохранения карт", m))
	var row_gen := HFlowContainer.new()
	row_gen.add_theme_constant_override("h_separation", int(m["sep"]))
	row_gen.add_theme_constant_override("v_separation", int(m["sep"]))
	dv.add_child(row_gen)
	for g in [
		["Горы и руда", "hills"],
		["Пещеры", "caves"],
		["Платформы", "platforms"],
		["Пустая", "empty"],
	]:
		var g_kind: String = str(g[1])
		var g_lbl: String = str(g[0])
		var gb := _make_btn(g_lbl, "Сгенерировать случайную карту", m)
		gb.pressed.connect(func():
			_record_undo()
			sim.generate_map(g_kind, int(rng.randi()))
			_refresh_canvas()
			_show_toast("Карта: %s" % g_lbl)
			_set_drawer_open(false)
		)
		row_gen.add_child(gb)

	var row_slots := HFlowContainer.new()
	row_slots.add_theme_constant_override("h_separation", int(m["sep"]))
	row_slots.add_theme_constant_override("v_separation", int(m["sep"]))
	dv.add_child(row_slots)
	for slot in [1, 2, 3]:
		var slot_n: int = slot
		var bs := _make_btn("Сохр. #%d" % slot_n, "Сохранить карту в память", m)
		bs.pressed.connect(func(): _save_map_slot(slot_n))
		row_slots.add_child(bs)
		var bl := _make_btn("Загр. #%d" % slot_n, "Загрузить карту из памяти", m)
		bl.pressed.connect(func():
			_load_map_slot(slot_n)
			_set_drawer_open(false)
		)
		row_slots.add_child(bl)

	# Undo/Redo + Snapshot + UI scale
	dv.add_child(_make_section_label("История, снимок и размер UI", m))
	var row_misc := HFlowContainer.new()
	row_misc.add_theme_constant_override("h_separation", int(m["sep"]))
	row_misc.add_theme_constant_override("v_separation", int(m["sep"]))
	dv.add_child(row_misc)

	btn_drawer_undo = _make_btn("Назад", "Отменить [Ctrl+Z]", m)
	btn_drawer_undo.pressed.connect(_do_undo)
	row_misc.add_child(btn_drawer_undo)

	btn_drawer_redo = _make_btn("Повтор", "Вернуть [Ctrl+Y]", m)
	btn_drawer_redo.pressed.connect(_do_redo)
	row_misc.add_child(btn_drawer_redo)

	var btn_save := _make_btn("Снимок", "Сохранить снимок [F5]", m)
	btn_save.pressed.connect(_save_snap)
	row_misc.add_child(btn_save)

	var btn_load := _make_btn("Сбросить", "Вернуть снимок [F9]", m)
	btn_load.pressed.connect(_load_snap)
	row_misc.add_child(btn_load)

	for i in range(UI_SCALE_LABELS.size()):
		var mode: int = i
		var ub := _make_toggle_btn("UI: %s" % str(UI_SCALE_LABELS[mode]), "Размер кнопок и текста", mode == ui_scale_mode, m)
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
	fm.add_theme_constant_override("margin_left", int(m["float_pad"]))
	fm.add_theme_constant_override("margin_right", int(m["float_pad"]))
	fm.add_theme_constant_override("margin_top", int(m["float_pad"]))
	fm.mouse_filter = Control.MOUSE_FILTER_IGNORE
	floating_hud.add_child(fm)

	var frow := HBoxContainer.new()
	frow.add_theme_constant_override("separation", int(m["sep"]))
	frow.mouse_filter = Control.MOUSE_FILTER_IGNORE
	fm.add_child(frow)

	var btn_show := _make_btn("Меню", "Показать интерфейс [H]", m)
	btn_show.modulate.a = 0.92
	_apply_accent_btn_style(btn_show, Color(0.10, 0.14, 0.22, 0.92), Color(0.45, 0.68, 0.96), m)
	btn_show.pressed.connect(func(): _set_menu_hidden(false))
	frow.add_child(btn_show)

	var f_spacer := Control.new()
	f_spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	f_spacer.mouse_filter = Control.MOUSE_FILTER_IGNORE
	frow.add_child(f_spacer)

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
	floating_lbl_status.add_theme_font_size_override("font_size", int(m["font_sm"]))
	floating_lbl_status.add_theme_color_override("font_color", Color(0.90, 0.94, 1.0))
	floating_lbl_status.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
	stat_pill.add_child(floating_lbl_status)

	floating_btn_zoom = _make_btn("%.1fx" % cam_zoom, "Сбросить зум [0]", m)
	floating_btn_zoom.modulate.a = 0.88
	_apply_accent_btn_style(floating_btn_zoom, Color(0.28, 0.36, 0.16), Color(0.72, 0.90, 0.38), m)
	floating_btn_zoom.pressed.connect(_reset_zoom)
	frow.add_child(floating_btn_zoom)

	floating_btn_speed = _make_toggle_btn(str(SPEED_LABELS[sim_speed_idx]), "Скорость времени", sim_speed_idx != 3, m)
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
	var vp_size: Vector2 = get_viewport_rect().size
	if is_android:
		var sa: Rect2i = DisplayServer.get_display_safe_area()
		var ws: Vector2i = DisplayServer.window_get_size()
		if ws.x > 0 and ws.y > 0 and sa.size.x > 0 and sa.size.y > 0:
			var sx: float = vp_size.x / float(ws.x)
			var sy: float = vp_size.y / float(ws.y)
			left = int(maxf(0.0, sa.position.x * sx))
			top = int(maxf(0.0, sa.position.y * sy))
			right = int(maxf(0.0, (ws.x - (sa.position.x + sa.size.x)) * sx))
			bottom = int(maxf(0.0, (ws.y - (sa.position.y + sa.size.y)) * sy))
	safe_margin.add_theme_constant_override("margin_left", left)
	safe_margin.add_theme_constant_override("margin_right", right)
	safe_margin.add_theme_constant_override("margin_top", top)
	safe_margin.add_theme_constant_override("margin_bottom", bottom)

	if drawer_panel != null:
		var m: Dictionary = _m()
		var avail_w: float = maxf(320.0, vp_size.x - left - right - 24.0)
		var avail_h: float = maxf(240.0, vp_size.y - top - bottom - (float(m["btn_h"]) + 36.0))
		var target_w: float = minf(float(m["drawer_w"]), avail_w)
		drawer_panel.custom_minimum_size = Vector2(target_w, 0)
		drawer_panel.size.x = target_w
		var d_scroll := drawer_panel.get_child(0) as ScrollContainer
		if d_scroll != null:
			d_scroll.custom_minimum_size = Vector2(target_w - 32.0, minf(470.0, avail_h))

func _apply_visibility_state() -> void:
	top_panel.visible = not menu_hidden
	bot_panel.visible = not menu_hidden
	palette_content.visible = not palette_hidden
	btn_palette_toggle.text = "▲" if palette_hidden else "▼"
	floating_hud.visible = menu_hidden
	drawer_layer.visible = drawer_open and not menu_hidden
	_apply_simple_btn_style(btn_drawer_toggle, drawer_open, _m())
	call_deferred("_update_canvas_transform")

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
	if open:
		_update_undo_ui()
	_apply_visibility_state()

func _set_ui_scale_mode(mode: int) -> void:
	ui_scale_mode = clampi(mode, 0, 2)
	_save_settings()
	_rebuild_ui()
	_show_toast("Размер интерфейса: %s" % str(UI_SCALE_LABELS[ui_scale_mode]))

func _cycle_speed() -> void:
	_set_speed_idx((sim_speed_idx + 1) % SPEED_STEPS.size())

func _set_speed_idx(idx: int) -> void:
	sim_speed_idx = clampi(idx, 0, SPEED_STEPS.size() - 1)
	var lbl: String = str(SPEED_LABELS[sim_speed_idx])
	var m: Dictionary = _m()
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

# --- CAMERA ZOOM & PAN ---
func _get_base_fit_scale() -> float:
	if canvas_holder == null:
		return 1.0
	var sz: Vector2 = canvas_holder.size
	if sz.x <= 0.0 or sz.y <= 0.0:
		return 1.0
	return minf(sz.x / float(sim_width), sz.y / float(sim_height))

func _clamp_camera() -> void:
	cam_zoom = clampf(cam_zoom, MIN_ZOOM, MAX_ZOOM)
	if cam_zoom <= 1.001:
		cam_zoom = 1.0
		cam_center = Vector2(sim_width * 0.5, sim_height * 0.5)
		return
	var sz: Vector2 = canvas_holder.size if canvas_holder != null else Vector2(sim_width, sim_height)
	var px_scale: float = _get_base_fit_scale() * cam_zoom
	if px_scale <= 0.0:
		return
	var half_vis_w: float = (sz.x * 0.5) / px_scale
	var half_vis_h: float = (sz.y * 0.5) / px_scale
	if half_vis_w >= sim_width * 0.5:
		cam_center.x = sim_width * 0.5
	else:
		cam_center.x = clampf(cam_center.x, half_vis_w, float(sim_width) - half_vis_w)
	if half_vis_h >= sim_height * 0.5:
		cam_center.y = sim_height * 0.5
	else:
		cam_center.y = clampf(cam_center.y, half_vis_h, float(sim_height) - half_vis_h)

func _get_image_rect() -> Rect2:
	if canvas_holder == null:
		return Rect2(0, 0, sim_width, sim_height)
	var sz: Vector2 = canvas_holder.size
	if sz.x <= 0.0 or sz.y <= 0.0:
		return Rect2(0, 0, sim_width, sim_height)
	var s: float = _get_base_fit_scale() * cam_zoom
	var draw_size := Vector2(sim_width * s, sim_height * s)
	var screen_origin: Vector2 = sz * 0.5 - cam_center * s
	return Rect2(screen_origin, draw_size)

func _update_canvas_transform() -> void:
	if canvas_holder == null or canvas_rect == null:
		return
	_clamp_camera()
	var rect: Rect2 = _get_image_rect()
	canvas_rect.position = rect.position
	canvas_rect.size = rect.size
	_update_zoom_ui()
	cursor_overlay.queue_redraw()

func _zoom_around_screen_point(target_zoom: float, holder_pos: Vector2) -> void:
	var old_s: float = _get_base_fit_scale() * cam_zoom
	if old_s <= 0.0:
		return
	var sz: Vector2 = canvas_holder.size
	var world_pt: Vector2 = cam_center + (holder_pos - sz * 0.5) / old_s
	cam_zoom = clampf(target_zoom, MIN_ZOOM, MAX_ZOOM)
	var new_s: float = _get_base_fit_scale() * cam_zoom
	if new_s > 0.0:
		cam_center = world_pt - (holder_pos - sz * 0.5) / new_s
	_update_canvas_transform()

func _reset_zoom() -> void:
	cam_zoom = 1.0
	cam_center = Vector2(sim_width * 0.5, sim_height * 0.5)
	_update_canvas_transform()
	_show_toast("Зум сброшен: 1x")

func _update_zoom_ui() -> void:
	var zoomed: bool = cam_zoom > 1.05
	var txt: String = "%.1fx" % cam_zoom
	if btn_zoom_reset != null:
		btn_zoom_reset.visible = zoomed
		btn_zoom_reset.text = txt
	if floating_btn_zoom != null:
		floating_btn_zoom.visible = zoomed
		floating_btn_zoom.text = txt

func _screen_to_grid(holder_pos: Vector2) -> Vector2i:
	var rect: Rect2 = _get_image_rect()
	if rect.size.x <= 0.0 or rect.size.y <= 0.0:
		return Vector2i(-1, -1)
	var gx: int = int(floor((holder_pos.x - rect.position.x) / rect.size.x * sim_width))
	var gy: int = int(floor((holder_pos.y - rect.position.y) / rect.size.y * sim_height))
	if gx < 0 or gy < 0 or gx >= sim_width or gy >= sim_height:
		return Vector2i(-1, -1)
	return Vector2i(gx, gy)

# --- UNDO / REDO ---
func _record_undo() -> void:
	sim.push_undo()
	_update_undo_ui()

func _do_undo() -> void:
	if sim.undo():
		_refresh_canvas()
		_show_toast("Отменено")
	else:
		_show_toast("Нечего отменять")
	_update_undo_ui()

func _do_redo() -> void:
	if sim.redo():
		_refresh_canvas()
		_show_toast("Возвращено")
	else:
		_show_toast("Нечего возвращать")
	_update_undo_ui()

func _update_undo_ui() -> void:
	var cu: bool = sim.can_undo()
	var cr: bool = sim.can_redo()
	if btn_undo != null:
		btn_undo.modulate.a = 1.0 if cu else 0.48
	if btn_drawer_undo != null:
		btn_drawer_undo.modulate.a = 1.0 if cu else 0.48
	if btn_drawer_redo != null:
		btn_drawer_redo.modulate.a = 1.0 if cr else 0.48

func _build_palette(m: Dictionary) -> void:
	for cat_raw in CATEGORY_ORDER:
		var cat_name: String = str(cat_raw)
		for item in elements:
			if bool(item.get("visible", true)) and str(item["category"]) == cat_name:
				var eid: int = int(item["id"])
				var col := Color8(int(item["r"]), int(item["g"]), int(item["b"]))
				var btn := Button.new()
				btn.text = str(item["name"])
				btn.tooltip_text = "%s — %s" % [str(item["name"]), str(item["desc"])]
				btn.focus_mode = Control.FOCUS_NONE
				btn.mouse_filter = Control.MOUSE_FILTER_PASS
				btn.custom_minimum_size = Vector2(int(m["chip_w"]), int(m["chip_h"]))
				btn.add_theme_font_size_override("font_size", int(m["font"]))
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
	var m: Dictionary = _m()
	for k in category_buttons.keys():
		_apply_simple_btn_style(category_buttons[k], str(k) == cat, m)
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
	sb.border_width_left = int(m["chip_border"])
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
	var tr: int = int(m["track"])
	var track := StyleBoxFlat.new()
	track.bg_color = Color(0.18, 0.22, 0.30)
	track.set_corner_radius_all(tr)
	track.content_margin_top = float(tr) * 0.5
	track.content_margin_bottom = float(tr) * 0.5
	slider.add_theme_stylebox_override("slider", track)

	var fill := StyleBoxFlat.new()
	fill.bg_color = Color(0.42, 0.70, 1.0)
	fill.set_corner_radius_all(tr)
	slider.add_theme_stylebox_override("grabber_area", fill)
	slider.add_theme_stylebox_override("grabber_area_highlight", fill)

	var gsz: int = int(m["grabber"])
	var thumb_tex := _make_round_thumb_texture(gsz, Color(0.95, 0.97, 1.0), Color(0.28, 0.54, 0.90))
	slider.add_theme_icon_override("grabber", thumb_tex)
	slider.add_theme_icon_override("grabber_highlight", thumb_tex)

func _make_round_thumb_texture(size: int, inner: Color, ring: Color) -> ImageTexture:
	var img := Image.create(size, size, false, Image.FORMAT_RGBA8)
	var half: float = float(size - 1) * 0.5
	for y in range(size):
		for x in range(size):
			var dx: float = float(x) - half
			var dy: float = float(y) - half
			var dist: float = sqrt(dx * dx + dy * dy)
			if dist > half:
				img.set_pixel(x, y, Color(0, 0, 0, 0))
			elif dist > half - 2.5:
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
	l.add_theme_font_size_override("font_size", int(m["font_sm"]))
	l.add_theme_color_override("font_color", Color(0.64, 0.76, 0.92))
	return l

func _make_btn(label: String, tip: String, m: Dictionary, in_scroll: bool = false) -> Button:
	var b := Button.new()
	b.text = label
	b.tooltip_text = tip
	b.focus_mode = Control.FOCUS_NONE
	b.mouse_filter = Control.MOUSE_FILTER_PASS if in_scroll else Control.MOUSE_FILTER_STOP
	b.custom_minimum_size = Vector2(0, int(m["btn_h"]))
	b.add_theme_font_size_override("font_size", int(m["font"]))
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
	sb.content_margin_left = int(m["btn_pad_x"])
	sb.content_margin_right = int(m["btn_pad_x"])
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
	s.custom_minimum_size = Vector2(2, int(float(m["btn_h"]) * 0.65))
	return s

func _select_element(eid: int, switch_to_draw: bool = true) -> void:
	selected_elem = eid
	if switch_to_draw and tool_mode in [ToolMode.ERASE, ToolMode.IGNITE, ToolMode.EXPLODE, ToolMode.PICK, ToolMode.PAN]:
		_set_tool(ToolMode.DRAW)
	var m: Dictionary = _m()
	for id in elem_buttons.keys():
		var b: Button = elem_buttons[id]
		var col: Color = b.get_meta("swatch_color")
		_style_elem_button(b, col, int(id) == eid, m)
	if elem_by_id.has(eid):
		var info: Dictionary = elem_by_id[eid]
		lbl_selected.text = "%s — %s" % [str(info["name"]), str(info["desc"])]
	cursor_overlay.queue_redraw()

func _set_tool(mode: int) -> void:
	tool_mode = mode
	shape_dragging = false
	touch_shape_id = -1
	var m: Dictionary = _m()
	for tm in tool_buttons.keys():
		_apply_simple_btn_style(tool_buttons[tm], int(tm) == mode, m)
	if mode == ToolMode.LINE:
		_show_toast("Линия: проведи от точки А до Б")
	elif mode == ToolMode.RECT:
		_show_toast("Рамка (%s): растяни угол до угла" % ("залитая" if rect_filled else "полая"))
	elif mode == ToolMode.FILL:
		_show_toast("Заливка: нажми внутри замкнутой области")
	elif mode == ToolMode.PAN:
		_show_toast("Обзор: двигай экран пальцем (щипок — зум)")
	cursor_overlay.queue_redraw()

func _toggle_pause() -> void:
	paused = not paused
	var lbl: String = "Пуск" if paused else "Пауза"
	var m: Dictionary = _m()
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

func _toggle_rect_fill() -> void:
	rect_filled = not rect_filled
	btn_rect_fill.text = "Рамка: залита" if rect_filled else "Рамка: полая"
	_apply_simple_btn_style(btn_rect_fill, rect_filled, _m())
	_show_toast(btn_rect_fill.text)

func _toggle_grid() -> void:
	show_grid = not show_grid
	_save_settings()
	_apply_simple_btn_style(btn_grid, show_grid, _m())
	cursor_overlay.queue_redraw()
	_show_toast("Сетка при зуме ВКЛ" if show_grid else "Сетка при зуме ВЫКЛ")

func _toggle_shape() -> void:
	brush_shape = 1 - brush_shape
	btn_shape.text = "●" if brush_shape == 0 else "■"
	cursor_overlay.queue_redraw()

func _cycle_logic_dir() -> void:
	logic_dir = (logic_dir + 1) % 4
	sim.set_logic_dir(logic_dir)
	if btn_logic_dir != null:
		btn_logic_dir.text = "Вых: %s" % str(LOGIC_DIR_LABELS[logic_dir])
	_show_toast("Выход новых нод: %s" % str(LOGIC_DIR_LABELS[logic_dir]))

func _recreate_texture() -> void:
	var bytes: PackedByteArray = sim.render_rgba(heat_view)
	image = Image.create_from_data(sim_width, sim_height, false, Image.FORMAT_RGBA8, bytes)
	texture = ImageTexture.create_from_image(image)
	if canvas_rect != null:
		canvas_rect.texture = texture
	_reset_zoom()

func _change_map_size(w: int, h: int) -> void:
	sim_width = w
	sim_height = h
	sim.init_world(w, h)
	sim.set_border_mode(border_mode)
	sim.set_gravity_dir(grav_dir)
	sim.set_ambient_temp(ambient_temp)
	sim.set_logic_dir(logic_dir)
	_recreate_texture()
	var m := _m()
	var cur_key := "%dx%d" % [w, h]
	for k in size_buttons.keys():
		_apply_simple_btn_style(size_buttons[k], k == cur_key, m)
	_update_undo_ui()
	_show_toast("Новый размер карты: %dx%d" % [w, h])

func _set_border_mode(mode: int) -> void:
	border_mode = mode
	sim.set_border_mode(mode)
	var m := _m()
	for k in border_buttons.keys():
		_apply_simple_btn_style(border_buttons[k], int(k) == mode, m)
	_show_toast("Границы: %s" % str(BORDER_LABELS[mode]))

func _set_gravity_dir(dir: int) -> void:
	grav_dir = dir
	sim.set_gravity_dir(dir)
	var m := _m()
	for k in grav_buttons.keys():
		_apply_simple_btn_style(grav_buttons[k], int(k) == dir, m)
	if btn_gravity != null:
		_apply_simple_btn_style(btn_gravity, dir != 0, m)
	_show_toast("Гравитация: %s" % str(GRAV_LABELS[dir + 1]))

func _save_map_slot(slot: int) -> void:
	DirAccess.make_dir_recursive_absolute(ProjectSettings.globalize_path(MAPS_DIR))
	var path := "%s/slot_%d.pbm" % [MAPS_DIR, slot]
	var bytes: PackedByteArray = sim.serialize_map()
	var f := FileAccess.open(path, FileAccess.WRITE)
	if f == null:
		_show_toast("Ошибка записи карты #%d" % slot)
		return
	f.store_buffer(bytes)
	f.close()
	_show_toast("Карта сохранена в слот #%d (%.1f КБ)" % [slot, bytes.size() / 1024.0])

func _load_map_slot(slot: int) -> void:
	var path := "%s/slot_%d.pbm" % [MAPS_DIR, slot]
	if not FileAccess.file_exists(path):
		_show_toast("Слот #%d пуст — сначала сохрани карту" % slot)
		return
	var f := FileAccess.open(path, FileAccess.READ)
	if f == null:
		_show_toast("Ошибка чтения слота #%d" % slot)
		return
	var bytes := f.get_buffer(f.get_length())
	f.close()
	if sim.deserialize_map(bytes):
		sim_width = sim.get_width()
		sim_height = sim.get_height()
		border_mode = sim.get_border_mode()
		grav_dir = sim.get_gravity_dir()
		ambient_temp = sim.get_ambient_temp()
		_recreate_texture()
		if slider_ambient != null:
			slider_ambient.value = ambient_temp
		_show_toast("Загружен слот #%d (%dx%d)" % [slot, sim_width, sim_height])
	else:
		_show_toast("Повреждённый файл в слоте #%d" % slot)

func _load_preset(preset_id: String, label: String) -> void:
	_record_undo()
	if preset_id == "clear":
		sim.clear()
		_show_toast("Поле очищено")
	else:
		sim.load_preset(preset_id)
		match preset_id:
			"foundry":
				_show_toast("Литейня: Медь+Олово=Бронза, Медь+Цинк=Латунь, Металл+Уголь=Сталь, Золото+Медь=Электрум!")
			"logic":
				_show_toast("Логика: нажми инструментом «Огонь» на красные/зелёные тумблеры!")
			"kettle":
				_show_toast("Чайник: жар идёт через металл, вода кипит и пускает пар!")
			"fireworks":
				_show_toast("Салют: батарея запускает цветные ракеты и TNT!")
			"weather":
				_show_toast("Погода: дождь, молния в TNT и бассейн ртути!")
			"cryo":
				_show_toast("Азот -196°C над лавой + опреснитель рассола справа!")
			_:
				_show_toast("Сцена: %s" % label)
	_refresh_canvas()

func _save_snap() -> void:
	sim.save_snapshot()
	_show_toast("Снимок сохранён")

func _load_snap() -> void:
	if sim.load_snapshot():
		_update_undo_ui()
		_show_toast("Снимок восстановлен")
		_refresh_canvas()
	else:
		_show_toast("Сначала нажми «Снимок»")

func _show_toast(msg: String) -> void:
	toast_text_cache = msg
	lbl_toast.text = msg
	lbl_toast.modulate.a = 1.0
	toast_timer = 2.8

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
			if prev.x < 0 and sim.toggle_switch_at(gp.x, gp.y):
				_trigger_haptic(18)
				_show_toast("Тумблер переключён!")
			else:
				sim.ignite(gp.x, gp.y, maxi(2, brush_radius))
		ToolMode.FILL:
			var count: int = sim.flood_fill(gp.x, gp.y, selected_elem)
			if count > 0:
				_show_toast("Залито клеток: %d" % count)
		ToolMode.PICK:
			var id: int = sim.get_element_at(gp.x, gp.y)
			if id >= 0 and elem_by_id.has(id):
				_select_element(id)
				var tmp: int = int(round(sim.get_temp_at(gp.x, gp.y)))
				_show_toast("Выбран: %s (%d°C)" % [str(elem_by_id[id]["name"]), tmp])
		_:
			if prev.x >= 0:
				sim.draw_line(prev.x, prev.y, gp.x, gp.y, brush_radius, brush_shape, selected_elem, replace_mode)
			else:
				sim.draw_brush(gp.x, gp.y, brush_radius, brush_shape, selected_elem, replace_mode)

func _commit_shape(start: Vector2i, end: Vector2i) -> void:
	if start.x < 0 or end.x < 0:
		return
	_record_undo()
	if tool_mode == ToolMode.LINE:
		sim.draw_line(start.x, start.y, end.x, end.y, brush_radius, brush_shape, selected_elem, replace_mode)
	elif tool_mode == ToolMode.RECT:
		var thickness: int = maxi(1, brush_radius / 2 + 1)
		sim.draw_rect(start.x, start.y, end.x, end.y, thickness, rect_filled, selected_elem, replace_mode)
	_refresh_canvas()

func _trigger_haptic(ms: int) -> void:
	if not is_android:
		return
	var now: int = Time.get_ticks_msec()
	if now - last_haptic_ms > 90:
		last_haptic_ms = now
		Input.vibrate_handheld(ms)

func _input(event: InputEvent) -> void:
	if event is InputEventKey and event.pressed and not event.echo:
		var ctrl: bool = Input.is_key_pressed(KEY_CTRL)
		if ctrl and event.keycode == KEY_Z:
			_do_undo()
			return
		if ctrl and event.keycode == KEY_Y:
			_do_redo()
			return
		match event.keycode:
			KEY_SPACE: _toggle_pause()
			KEY_PERIOD: _step_once()
			KEY_S: _cycle_speed()
			KEY_H: _toggle_menu_hidden()
			KEY_TAB: _toggle_palette_hidden()
			KEY_0: _reset_zoom()
			KEY_G: _toggle_gravity()
			KEY_T: _toggle_heat()
			KEY_R: _toggle_replace()
			KEY_B: _toggle_shape()
			KEY_D: _set_tool(ToolMode.DRAW)
			KEY_L: _set_tool(ToolMode.LINE)
			KEY_K: _set_tool(ToolMode.RECT)
			KEY_F: _set_tool(ToolMode.FILL)
			KEY_E: _set_tool(ToolMode.IGNITE)
			KEY_X: _set_tool(ToolMode.EXPLODE)
			KEY_Q: _pick_hovered()
			KEY_V: _set_tool(ToolMode.PAN)
			KEY_C: _load_preset("clear", "Очистить")
			KEY_1: _load_preset("bunker", "Бункер")
			KEY_2: _load_preset("lab", "Лаб")
			KEY_3: _load_preset("volcano", "Вулкан")
			KEY_4: _load_preset("circuit", "Схема")
			KEY_5: _load_preset("kettle", "Чайник")
			KEY_6: _load_preset("fireworks", "Салют")
			KEY_7: _load_preset("weather", "Погода")
			KEY_8: _load_preset("cryo", "Азот")
			KEY_9: _load_preset("foundry", "Литейня")
			KEY_N: _load_preset("logic", "Логика")
			KEY_O: _cycle_logic_dir()
			KEY_F5: _save_snap()
			KEY_F9: _load_snap()
			KEY_BRACKETLEFT: slider_brush.value = maxf(0.0, slider_brush.value - 1.0)
			KEY_BRACKETRIGHT: slider_brush.value = minf(20.0, slider_brush.value + 1.0)

func _on_canvas_gui_input(event: InputEvent) -> void:
	if drawer_open:
		return

	# --- ANDROID MULTI-TOUCH + PINCH-TO-ZOOM & TWO-FINGER PAN ---
	if event is InputEventScreenTouch:
		var tid: int = event.index
		var pos: Vector2 = event.position
		if event.pressed:
			active_touches[tid] = pos
			mouse_in_canvas = false
			if active_touches.size() >= 2:
				# Enter pinch-zoom/pan mode cleanly!
				pinch_active = true
				shape_dragging = false
				touch_shape_id = -1
				touch_pan_id = -1
				touch_last_grid.clear()
				var keys: Array = active_touches.keys()
				var p0: Vector2 = active_touches[keys[0]]
				var p1: Vector2 = active_touches[keys[1]]
				pinch_prev_dist = p0.distance_to(p1)
				pinch_prev_mid = (p0 + p1) * 0.5
				cursor_overlay.queue_redraw()
			elif not pinch_active:
				if tool_mode == ToolMode.PAN:
					touch_pan_id = tid
					touch_pan_last = pos
				elif tool_mode == ToolMode.LINE or tool_mode == ToolMode.RECT:
					var gp_s := _screen_to_grid(pos)
					if gp_s.x >= 0:
						touch_shape_id = tid
						shape_dragging = true
						shape_start = gp_s
						shape_end = gp_s
						hover_grid_pos = gp_s
						inspect_grid_pos = gp_s
						cursor_overlay.queue_redraw()
				else:
					var gp := _screen_to_grid(pos)
					hover_grid_pos = gp
					inspect_grid_pos = gp
					if gp.x >= 0:
						if tool_mode != ToolMode.PICK:
							_record_undo()
						touch_last_grid[tid] = gp
						_apply_tool_at(gp, Vector2i(-1, -1), false)
		else:
			if shape_dragging and tid == touch_shape_id and not pinch_active:
				_commit_shape(shape_start, shape_end)
				shape_dragging = false
				touch_shape_id = -1
				cursor_overlay.queue_redraw()
			if tid == touch_pan_id:
				touch_pan_id = -1
			active_touches.erase(tid)
			touch_last_grid.erase(tid)
			if active_touches.is_empty():
				pinch_active = false
		accept_event()
		return

	if event is InputEventScreenDrag:
		var tid: int = event.index
		var pos: Vector2 = event.position
		active_touches[tid] = pos

		if active_touches.size() >= 2:
			var keys: Array = active_touches.keys()
			var p0: Vector2 = active_touches[keys[0]]
			var p1: Vector2 = active_touches[keys[1]]
			var dist: float = p0.distance_to(p1)
			var mid: Vector2 = (p0 + p1) * 0.5
			if pinch_prev_dist > 12.0 and dist > 12.0:
				var scale_px: float = _get_base_fit_scale() * cam_zoom
				if scale_px > 0.0:
					cam_center -= (mid - pinch_prev_mid) / scale_px
				var ratio: float = dist / pinch_prev_dist
				_zoom_around_screen_point(cam_zoom * ratio, mid)
			pinch_prev_dist = dist
			pinch_prev_mid = mid
			accept_event()
			return

		if pinch_active:
			accept_event()
			return

		if tid == touch_pan_id:
			var s_pan: float = _get_base_fit_scale() * cam_zoom
			if s_pan > 0.0:
				cam_center -= (pos - touch_pan_last) / s_pan
				_update_canvas_transform()
			touch_pan_last = pos
			accept_event()
			return

		var gp := _screen_to_grid(pos)
		hover_grid_pos = gp
		if gp.x >= 0:
			inspect_grid_pos = gp

		if shape_dragging and tid == touch_shape_id:
			if gp.x >= 0:
				shape_end = gp
				cursor_overlay.queue_redraw()
			accept_event()
			return

		if tool_mode != ToolMode.EXPLODE and tool_mode != ToolMode.PICK and tool_mode != ToolMode.FILL:
			var prev: Vector2i = touch_last_grid.get(tid, Vector2i(-1, -1))
			_apply_tool_at(gp, prev, false)
			touch_last_grid[tid] = gp
		accept_event()
		return

	# --- DESKTOP MOUSE ---
	if event is InputEventMouseButton:
		if event.device == InputEvent.DEVICE_ID_EMULATION:
			return
		var local: Vector2 = event.position
		var gp := _screen_to_grid(local)

		if event.button_index == MOUSE_BUTTON_WHEEL_UP and event.pressed:
			if Input.is_key_pressed(KEY_CTRL) or Input.is_key_pressed(KEY_ALT):
				_zoom_around_screen_point(cam_zoom * 1.18, local)
			else:
				slider_brush.value = minf(20.0, slider_brush.value + 1.0)
			accept_event()
			return
		elif event.button_index == MOUSE_BUTTON_WHEEL_DOWN and event.pressed:
			if Input.is_key_pressed(KEY_CTRL) or Input.is_key_pressed(KEY_ALT):
				_zoom_around_screen_point(cam_zoom / 1.18, local)
			else:
				slider_brush.value = maxf(0.0, slider_brush.value - 1.0)
			accept_event()
			return

		if event.button_index == MOUSE_BUTTON_MIDDLE:
			if event.pressed:
				panning_mouse = true
				pan_last_pos = local
			else:
				panning_mouse = false
			accept_event()
			return

		if event.button_index == MOUSE_BUTTON_LEFT:
			if event.pressed:
				if tool_mode == ToolMode.PAN:
					panning_mouse = true
					pan_last_pos = local
					accept_event()
					return
				if gp.x >= 0:
					inspect_grid_pos = gp
					if tool_mode == ToolMode.EXPLODE or tool_mode == ToolMode.PICK or tool_mode == ToolMode.FILL:
						if tool_mode != ToolMode.PICK:
							_record_undo()
						_apply_tool_at(gp, Vector2i(-1, -1), false)
						_refresh_canvas()
						accept_event()
						return
					elif tool_mode == ToolMode.LINE or tool_mode == ToolMode.RECT or (Input.is_key_pressed(KEY_SHIFT) and tool_mode == ToolMode.DRAW):
						shape_dragging = true
						shape_start = gp
						shape_end = gp
						hover_grid_pos = gp
						cursor_overlay.queue_redraw()
						accept_event()
						return
					else:
						_record_undo()
						drawing = true
						erasing = false
						last_grid_pos = gp
						_apply_tool_at(gp, Vector2i(-1, -1), false)
						accept_event()
			else:
				panning_mouse = false
				if shape_dragging:
					if tool_mode == ToolMode.DRAW:
						_record_undo()
						sim.draw_line(shape_start.x, shape_start.y, shape_end.x, shape_end.y, brush_radius, brush_shape, selected_elem, replace_mode)
						_refresh_canvas()
					else:
						_commit_shape(shape_start, shape_end)
					shape_dragging = false
				drawing = false
				cursor_overlay.queue_redraw()

		elif event.button_index == MOUSE_BUTTON_RIGHT:
			if event.pressed and gp.x >= 0:
				_record_undo()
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
		var local: Vector2 = event.position
		if panning_mouse:
			var s_pan_m: float = _get_base_fit_scale() * cam_zoom
			if s_pan_m > 0.0:
				cam_center -= (local - pan_last_pos) / s_pan_m
				_update_canvas_transform()
			pan_last_pos = local
			return
		var gp := _screen_to_grid(local)
		hover_grid_pos = gp
		if gp.x >= 0:
			inspect_grid_pos = gp
		if shape_dragging and gp.x >= 0:
			shape_end = gp
		elif drawing and gp.x >= 0:
			_apply_tool_at(gp, last_grid_pos, erasing)
			last_grid_pos = gp
		cursor_overlay.queue_redraw()

func _unhandled_input(event: InputEvent) -> void:
	if event is InputEventMouseButton and not event.pressed:
		if event.button_index == MOUSE_BUTTON_LEFT:
			if shape_dragging:
				if tool_mode == ToolMode.DRAW:
					_record_undo()
					sim.draw_line(shape_start.x, shape_start.y, shape_end.x, shape_end.y, brush_radius, brush_shape, selected_elem, replace_mode)
				else:
					_commit_shape(shape_start, shape_end)
				shape_dragging = false
			panning_mouse = false
			drawing = false
		elif event.button_index == MOUSE_BUTTON_RIGHT:
			erasing = false
			drawing = false
		elif event.button_index == MOUSE_BUTTON_MIDDLE:
			panning_mouse = false

func _pick_hovered() -> void:
	var gp := hover_grid_pos if hover_grid_pos.x >= 0 else inspect_grid_pos
	if gp.x < 0:
		return
	var id: int = sim.get_element_at(gp.x, gp.y)
	if id >= 0 and elem_by_id.has(id):
		_select_element(id)
		var tmp: int = int(round(sim.get_temp_at(gp.x, gp.y)))
		_show_toast("Выбран: %s (%d°C)" % [str(elem_by_id[id]["name"]), tmp])

func _process(delta: float) -> void:
	var dt: float = minf(delta, 0.05)

	if toast_timer > 0.0:
		toast_timer -= dt
		if toast_timer < 0.7:
			lbl_toast.modulate.a = maxf(0.0, toast_timer / 0.7)
		if toast_timer <= 0.0:
			lbl_toast.text = ""
			toast_text_cache = ""

	# Continuous pouring when holding finger/mouse still (never during pinch/shape/pan!)
	if not pinch_active and not shape_dragging and not drawer_open and not panning_mouse:
		if tool_mode in [ToolMode.DRAW, ToolMode.ERASE, ToolMode.IGNITE]:
			for tid in touch_last_grid.keys():
				var tp: Vector2i = touch_last_grid[tid]
				_apply_tool_at(tp, tp, false)
			if drawing and hover_grid_pos.x >= 0:
				_apply_tool_at(hover_grid_pos, hover_grid_pos, erasing)

	# Accumulator-driven time speed (0.1x bullet-time up to 2x!)
	if not paused:
		var speed: float = float(SPEED_STEPS[sim_speed_idx])
		sim_accum += dt * speed * BASE_STEP_HZ
		var steps: int = mini(int(floor(sim_accum)), 4)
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
	var base_rect: Rect2 = _get_image_rect()
	if shake > 0.05:
		canvas_rect.position = base_rect.position + Vector2(rng.randf_range(-shake, shake), rng.randf_range(-shake, shake))
	else:
		canvas_rect.position = base_rect.position

	var inspect_text: String = ""
	var inspect_temp: float = 22.0
	var gp := hover_grid_pos if hover_grid_pos.x >= 0 else inspect_grid_pos
	if gp.x >= 0:
		var hid: int = sim.get_element_at(gp.x, gp.y)
		inspect_temp = sim.get_temp_at(gp.x, gp.y)
		var hname: String = str(elem_by_id[hid]["name"]) if elem_by_id.has(hid) else "?"
		inspect_text = "%s %d°C  |  " % [hname, int(round(inspect_temp))]

	var status_str: String = "%s%d FPS" % [inspect_text, Engine.get_frames_per_second()]
	var full_status: String = "%s%d кл. | %d FPS" % [inspect_text, sim.get_active_count(), Engine.get_frames_per_second()]
	lbl_status.text = status_str if is_android else full_status
	floating_lbl_status.text = status_str

	var status_col := Color(0.84, 0.90, 0.98)
	if inspect_temp >= 90.0:
		status_col = Color(1.0, 0.72, 0.30)
	elif inspect_temp < 0.0:
		status_col = Color(0.55, 0.90, 1.0)
	lbl_status.add_theme_color_override("font_color", status_col)
	floating_lbl_status.add_theme_color_override("font_color", status_col)

func _refresh_canvas() -> void:
	var bytes: PackedByteArray = sim.render_rgba(heat_view)
	image.set_data(sim_width, sim_height, false, Image.FORMAT_RGBA8, bytes)
	texture.update(image)

func _draw_cursor_overlay() -> void:
	var rect: Rect2 = _get_image_rect()
	cursor_overlay.draw_rect(rect.grow(1.0), Color(0.26, 0.32, 0.44, 0.9), false, 1.5)

	var px: float = rect.size.x / float(sim_width)
	var py: float = rect.size.y / float(sim_height)

	# Crisp subtle pixel grid when zoomed in close (>= 3.0x)!
	if show_grid and cam_zoom >= 3.0 and px >= 8.0:
		var holder_sz: Vector2 = canvas_holder.size
		var gx0: int = maxi(0, int(floor(-rect.position.x / px)))
		var gx1: int = mini(sim_width, int(ceil((holder_sz.x - rect.position.x) / px)))
		var gy0: int = maxi(0, int(floor(-rect.position.y / py)))
		var gy1: int = mini(sim_height, int(ceil((holder_sz.y - rect.position.y) / py)))
		var grid_col := Color(1.0, 1.0, 1.0, 0.07)
		for gx in range(gx0, gx1 + 1):
			var lx: float = rect.position.x + float(gx) * px
			cursor_overlay.draw_line(Vector2(lx, maxf(0.0, rect.position.y)), Vector2(lx, minf(holder_sz.y, rect.position.y + rect.size.y)), grid_col, 1.0)
		for gy in range(gy0, gy1 + 1):
			var ly: float = rect.position.y + float(gy) * py
			cursor_overlay.draw_line(Vector2(maxf(0.0, rect.position.x), ly), Vector2(minf(holder_sz.x, rect.position.x + rect.size.x), ly), grid_col, 1.0)

	# Live preview for Line / Rect shape tools (works on both Android touch & desktop!)
	if shape_dragging and shape_start.x >= 0 and shape_end.x >= 0:
		var p_col := Color(1.0, 0.85, 0.35, 0.92)
		if elem_by_id.has(selected_elem):
			var einfo: Dictionary = elem_by_id[selected_elem]
			p_col = Color8(int(einfo["r"]), int(einfo["g"]), int(einfo["b"])).lightened(0.32)
			p_col.a = 0.92
		if tool_mode == ToolMode.RECT:
			var x0: int = mini(shape_start.x, shape_end.x)
			var x1: int = maxi(shape_start.x, shape_end.x)
			var y0: int = mini(shape_start.y, shape_end.y)
			var y1: int = maxi(shape_start.y, shape_end.y)
			var pr := Rect2(
				rect.position + Vector2(float(x0) * px, float(y0) * py),
				Vector2(float(x1 - x0 + 1) * px, float(y1 - y0 + 1) * py)
			)
			if rect_filled:
				var fill_c := Color(p_col.r, p_col.g, p_col.b, 0.25)
				cursor_overlay.draw_rect(pr, fill_c, true)
			var thick_px: float = maxf(2.0, float(maxi(1, brush_radius / 2 + 1)) * px)
			cursor_overlay.draw_rect(pr, p_col, false, thick_px)
		else:
			var sp := rect.position + Vector2((float(shape_start.x) + 0.5) * px, (float(shape_start.y) + 0.5) * py)
			var ep := rect.position + Vector2((float(shape_end.x) + 0.5) * px, (float(shape_end.y) + 0.5) * py)
			cursor_overlay.draw_line(sp, ep, p_col, maxf(2.0, (float(brush_radius) * 2.0 + 1.0) * px * 0.5))

	if not mouse_in_canvas or hover_grid_pos.x < 0 or is_android or tool_mode == ToolMode.PAN:
		return

	var center: Vector2 = rect.position + Vector2((float(hover_grid_pos.x) + 0.5) * px, (float(hover_grid_pos.y) + 0.5) * py)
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

	var draw_r: float = (float(brush_radius) + 0.5) * px
	if tool_mode == ToolMode.EXPLODE:
		draw_r = float(maxi(10, brush_radius * 2 + 8)) * px
	elif tool_mode == ToolMode.FILL:
		draw_r = maxf(6.0, px * 2.5)

	if brush_shape == 0 or tool_mode == ToolMode.EXPLODE or tool_mode == ToolMode.FILL:
		cursor_overlay.draw_arc(center, maxf(draw_r, 3.0), 0.0, TAU, 32, col, 1.5)
	else:
		var box := Rect2(center - Vector2(draw_r, draw_r), Vector2(draw_r * 2.0, draw_r * 2.0))
		cursor_overlay.draw_rect(box, col, false, 1.5)
