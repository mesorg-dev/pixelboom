#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Element {
    Empty = 0,
    Sand = 1,
    Water = 2,
    Stone = 3,
    Wood = 4,
    Metal = 5,
    Rust = 6,
    Gunpowder = 7,
    Nitro = 8,
    Fuse = 9,
    C4 = 10,
    Oil = 11,
    Acid = 12,
    Glass = 13,
    Fire = 14,
    Smoke = 15,
    Steam = 16,
    Lava = 17,
    Spark = 18,
    Thermite = 19,
    Ice = 20,
    Plant = 21,
    Ash = 22,
    Coal = 23,
    MoltenMetal = 24,
    Clone = 25,
    Void = 26,
    Tnt = 27,
    Ln2 = 28,
    Salt = 29,
    SaltWater = 30,
    Battery = 31,
    Firework = 32,
    Napalm = 33,
    Mercury = 34,
    Cloud = 35,
    Copper = 36,
    Tin = 37,
    Zinc = 38,
    Gold = 39,
    Bronze = 40,
    Brass = 41,
    Steel = 42,
    Electrum = 43,
    MoltenCopper = 44,
    MoltenTin = 45,
    MoltenZinc = 46,
    MoltenGold = 47,
    MoltenBronze = 48,
    MoltenBrass = 49,
    MoltenSteel = 50,
    MoltenElectrum = 51,
    Wire = 52,
    Switch = 53,
    Lamp = 54,
    NodeAnd = 55,
    NodeOr = 56,
    NodeNot = 57,
    NodeXor = 58,
    NodeDiode = 59,
    NodeLatch = 60,
}

impl Element {
    pub const COUNT: usize = 61;

    #[inline]
    pub fn from_u8(v: u8) -> Self {
        if (v as usize) < Self::COUNT {
            // SAFETY: repr(u8) covers contiguous values 0..COUNT.
            unsafe { std::mem::transmute::<u8, Element>(v) }
        } else {
            Element::Empty
        }
    }

    #[inline]
    pub fn meta(self) -> &'static ElementMeta {
        &ELEMENTS[self as usize]
    }

    #[inline]
    pub fn kind(self) -> ElementKind {
        self.meta().kind
    }

    #[inline]
    pub fn density(self) -> i16 {
        self.meta().density
    }

    #[inline]
    #[allow(dead_code)]
    pub fn is_empty(self) -> bool {
        self == Element::Empty
    }

    #[inline]
    pub fn is_solid(self) -> bool {
        matches!(self.kind(), ElementKind::Solid)
    }

    #[inline]
    pub fn is_powder(self) -> bool {
        matches!(self.kind(), ElementKind::Powder)
    }

    #[inline]
    pub fn is_liquid(self) -> bool {
        matches!(self.kind(), ElementKind::Liquid)
    }

    #[inline]
    pub fn is_gas(self) -> bool {
        matches!(self.kind(), ElementKind::Gas)
    }

    #[inline]
    pub fn conducts_electricity(self) -> bool {
        matches!(
            self,
            Element::Metal
                | Element::MoltenMetal
                | Element::Copper
                | Element::Tin
                | Element::Zinc
                | Element::Gold
                | Element::Bronze
                | Element::Brass
                | Element::Steel
                | Element::Electrum
                | Element::MoltenCopper
                | Element::MoltenTin
                | Element::MoltenZinc
                | Element::MoltenGold
                | Element::MoltenBronze
                | Element::MoltenBrass
                | Element::MoltenSteel
                | Element::MoltenElectrum
                | Element::Water
                | Element::SaltWater
                | Element::Mercury
                | Element::Battery
                | Element::Wire
                | Element::Lamp
        )
    }

    #[inline]
    pub fn is_logic_conductor(self) -> bool {
        matches!(
            self,
            Element::Wire
                | Element::Metal
                | Element::Copper
                | Element::Tin
                | Element::Zinc
                | Element::Gold
                | Element::Bronze
                | Element::Brass
                | Element::Steel
                | Element::Electrum
                | Element::Mercury
                | Element::SaltWater
                | Element::Lamp
        )
    }

    #[inline]
    pub fn is_logic_node(self) -> bool {
        matches!(
            self,
            Element::NodeAnd
                | Element::NodeOr
                | Element::NodeNot
                | Element::NodeXor
                | Element::NodeDiode
                | Element::NodeLatch
        )
    }

    #[inline]
    pub fn is_molten_metal(self) -> bool {
        matches!(
            self,
            Element::MoltenMetal
                | Element::MoltenCopper
                | Element::MoltenTin
                | Element::MoltenZinc
                | Element::MoltenGold
                | Element::MoltenBronze
                | Element::MoltenBrass
                | Element::MoltenSteel
                | Element::MoltenElectrum
        )
    }

    /// Returns `(molten_element, melt_temp_c)` for meltable solid metals/alloys.
    #[inline]
    pub fn molten_form(self) -> Option<(Element, f32)> {
        match self {
            Element::Metal => Some((Element::MoltenMetal, 1350.0)),
            Element::Copper => Some((Element::MoltenCopper, 1085.0)),
            Element::Tin => Some((Element::MoltenTin, 232.0)),
            Element::Zinc => Some((Element::MoltenZinc, 420.0)),
            Element::Gold => Some((Element::MoltenGold, 1064.0)),
            Element::Bronze => Some((Element::MoltenBronze, 950.0)),
            Element::Brass => Some((Element::MoltenBrass, 900.0)),
            Element::Steel => Some((Element::MoltenSteel, 1500.0)),
            Element::Electrum => Some((Element::MoltenElectrum, 1020.0)),
            _ => None,
        }
    }

    /// Returns `(solid_element, freeze_temp_c)` for molten metals/alloys.
    #[inline]
    pub fn solid_form(self) -> Option<(Element, f32)> {
        match self {
            Element::MoltenMetal => Some((Element::Metal, 1050.0)),
            Element::MoltenCopper => Some((Element::Copper, 900.0)),
            Element::MoltenTin => Some((Element::Tin, 200.0)),
            Element::MoltenZinc => Some((Element::Zinc, 380.0)),
            Element::MoltenGold => Some((Element::Gold, 900.0)),
            Element::MoltenBronze => Some((Element::Bronze, 820.0)),
            Element::MoltenBrass => Some((Element::Brass, 780.0)),
            Element::MoltenSteel => Some((Element::Steel, 1280.0)),
            Element::MoltenElectrum => Some((Element::Electrum, 880.0)),
            _ => None,
        }
    }

    /// Symmetric alloy smelting recipes between molten metals (and coal for steel!).
    #[inline]
    pub fn alloy_with(self, other: Element) -> Option<Element> {
        use Element::*;
        match (self, other) {
            (MoltenCopper, MoltenTin) | (MoltenTin, MoltenCopper) => Some(MoltenBronze),
            (MoltenCopper, MoltenZinc) | (MoltenZinc, MoltenCopper) => Some(MoltenBrass),
            (MoltenMetal, Coal) | (Coal, MoltenMetal) => Some(MoltenSteel),
            (MoltenGold, MoltenCopper) | (MoltenCopper, MoltenGold) => Some(MoltenElectrum),
            _ => None,
        }
    }

    #[inline]
    pub fn is_explosive(self) -> bool {
        matches!(self, Element::Gunpowder | Element::Nitro | Element::C4 | Element::Tnt)
    }

    #[inline]
    pub fn is_acid_proof(self) -> bool {
        matches!(
            self,
            Element::Empty
                | Element::Acid
                | Element::Glass
                | Element::Gold
                | Element::Clone
                | Element::Void
        )
    }

    #[inline]
    #[allow(dead_code)]
    pub fn is_hot_source(self) -> bool {
        matches!(self, Element::Fire | Element::Lava | Element::Thermite) || self.is_molten_metal()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ElementKind {
    Empty,
    Solid,
    Powder,
    Liquid,
    Gas,
    Energy,
}

pub struct ElementMeta {
    pub id: u8,
    pub key: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub color: [u8; 3],
    pub color_jitter: u8,
    pub kind: ElementKind,
    pub density: i16,
    pub blast_resistance: f32,
    pub acid_resistance: u8,
    pub default_temp: f32,
    pub description: &'static str,
    pub palette_visible: bool,
}

pub const ELEMENTS: [ElementMeta; Element::COUNT] = [
    ElementMeta {
        id: 0,
        key: "empty",
        name: "Ластик",
        category: "Особые",
        color: [28, 32, 42],
        color_jitter: 0,
        kind: ElementKind::Empty,
        density: 0,
        blast_resistance: 0.0,
        acid_resistance: 255,
        default_temp: 22.0,
        description: "Стирает материалы (также ПКМ)",
        palette_visible: true,
    },
    ElementMeta {
        id: 1,
        key: "sand",
        name: "Песок",
        category: "Сыпучие",
        color: [224, 192, 118],
        color_jitter: 22,
        kind: ElementKind::Powder,
        density: 60,
        blast_resistance: 0.25,
        acid_resistance: 35,
        default_temp: 22.0,
        description: "Сыпучий песок. Плавится в стекло от лавы/термита",
        palette_visible: true,
    },
    ElementMeta {
        id: 2,
        key: "water",
        name: "Вода",
        category: "Жидкости",
        color: [48, 138, 224],
        color_jitter: 14,
        kind: ElementKind::Liquid,
        density: 30,
        blast_resistance: 0.15,
        acid_resistance: 20,
        default_temp: 18.0,
        description: "Кипит в пар от жара (даже через металл!), тушит огонь, проводит ток",
        palette_visible: true,
    },
    ElementMeta {
        id: 3,
        key: "stone",
        name: "Камень",
        category: "Твёрдые",
        color: [118, 122, 130],
        color_jitter: 18,
        kind: ElementKind::Solid,
        density: 100,
        blast_resistance: 0.72,
        acid_resistance: 95,
        default_temp: 22.0,
        description: "Прочный камень. Выдерживает порох, трескается от C4",
        palette_visible: true,
    },
    ElementMeta {
        id: 4,
        key: "wood",
        name: "Дерево",
        category: "Твёрдые",
        color: [134, 84, 48],
        color_jitter: 18,
        kind: ElementKind::Solid,
        density: 90,
        blast_resistance: 0.36,
        acid_resistance: 45,
        default_temp: 22.0,
        description: "Горит, оставляет пепел и уголь",
        palette_visible: true,
    },
    ElementMeta {
        id: 5,
        key: "metal",
        name: "Металл",
        category: "Металлы",
        color: [152, 166, 182],
        color_jitter: 12,
        kind: ElementKind::Solid,
        density: 120,
        blast_resistance: 0.88,
        acid_resistance: 65,
        default_temp: 22.0,
        description: "Железо: плавится в расплав, с углём даёт Сталь!",
        palette_visible: true,
    },
    ElementMeta {
        id: 6,
        key: "rust",
        name: "Ржавчина",
        category: "Металлы",
        color: [148, 72, 42],
        color_jitter: 20,
        kind: ElementKind::Powder,
        density: 72,
        blast_resistance: 0.22,
        acid_resistance: 25,
        default_temp: 22.0,
        description: "Хрупкий окисленный металл, осыпается",
        palette_visible: true,
    },
    ElementMeta {
        id: 7,
        key: "gunpowder",
        name: "Порох",
        category: "Взрывчатка",
        color: [72, 72, 76],
        color_jitter: 16,
        kind: ElementKind::Powder,
        density: 54,
        blast_resistance: 0.05,
        acid_resistance: 20,
        default_temp: 22.0,
        description: "Взрывоопасный порошок. Детонирует от огня и искр",
        palette_visible: true,
    },
    ElementMeta {
        id: 8,
        key: "nitro",
        name: "Нитро",
        category: "Взрывчатка",
        color: [158, 224, 88],
        color_jitter: 16,
        kind: ElementKind::Liquid,
        density: 34,
        blast_resistance: 0.02,
        acid_resistance: 15,
        default_temp: 20.0,
        description: "Нестабильная жидкость. Очень мощная детонация!",
        palette_visible: true,
    },
    ElementMeta {
        id: 9,
        key: "fuse",
        name: "Фитиль",
        category: "Взрывчатка",
        color: [188, 154, 108],
        color_jitter: 14,
        kind: ElementKind::Solid,
        density: 80,
        blast_resistance: 0.12,
        acid_resistance: 25,
        default_temp: 22.0,
        description: "Медленно горит и поджигает порох/C4/нитро",
        palette_visible: true,
    },
    ElementMeta {
        id: 10,
        key: "c4",
        name: "C4",
        category: "Взрывчатка",
        color: [212, 204, 174],
        color_jitter: 10,
        kind: ElementKind::Solid,
        density: 85,
        blast_resistance: 0.08,
        acid_resistance: 50,
        default_temp: 22.0,
        description: "Пластит. Огромная ударная волна от искры или огня",
        palette_visible: true,
    },
    ElementMeta {
        id: 11,
        key: "oil",
        name: "Нефть",
        category: "Жидкости",
        color: [56, 44, 38],
        color_jitter: 10,
        kind: ElementKind::Liquid,
        density: 22,
        blast_resistance: 0.1,
        acid_resistance: 40,
        default_temp: 22.0,
        description: "Горючая жидкость. Плавает на воде, сильно дымит",
        palette_visible: true,
    },
    ElementMeta {
        id: 12,
        key: "acid",
        name: "Кислота",
        category: "Жидкости",
        color: [108, 244, 66],
        color_jitter: 18,
        kind: ElementKind::Liquid,
        density: 32,
        blast_resistance: 0.12,
        acid_resistance: 255,
        default_temp: 25.0,
        description: "Разъедает металл, дерево и камень. Не берёт стекло",
        palette_visible: true,
    },
    ElementMeta {
        id: 13,
        key: "glass",
        name: "Стекло",
        category: "Твёрдые",
        color: [164, 218, 232],
        color_jitter: 10,
        kind: ElementKind::Solid,
        density: 95,
        blast_resistance: 0.32,
        acid_resistance: 255,
        default_temp: 22.0,
        description: "Стойко к кислоте, но колется от взрывов",
        palette_visible: true,
    },
    ElementMeta {
        id: 14,
        key: "fire",
        name: "Огонь",
        category: "Огонь/Ток",
        color: [255, 140, 32],
        color_jitter: 30,
        kind: ElementKind::Energy,
        density: -10,
        blast_resistance: 0.0,
        acid_resistance: 255,
        default_temp: 650.0,
        description: "Поджигает дерево, порох, нефть и фитили",
        palette_visible: true,
    },
    ElementMeta {
        id: 15,
        key: "smoke",
        name: "Дым",
        category: "Особые",
        color: [92, 96, 102],
        color_jitter: 18,
        kind: ElementKind::Gas,
        density: -18,
        blast_resistance: 0.0,
        acid_resistance: 255,
        default_temp: 80.0,
        description: "Поднимающийся дым, постепенно рассеивается",
        palette_visible: false,
    },
    ElementMeta {
        id: 16,
        key: "steam",
        name: "Пар",
        category: "Особые",
        color: [212, 224, 236],
        color_jitter: 16,
        kind: ElementKind::Gas,
        density: -14,
        blast_resistance: 0.0,
        acid_resistance: 255,
        default_temp: 120.0,
        description: "Горячий пар, конденсируется обратно в воду",
        palette_visible: true,
    },
    ElementMeta {
        id: 17,
        key: "lava",
        name: "Лава",
        category: "Огонь/Ток",
        color: [248, 86, 20],
        color_jitter: 22,
        kind: ElementKind::Liquid,
        density: 46,
        blast_resistance: 0.4,
        acid_resistance: 200,
        default_temp: 1250.0,
        description: "Плавит песок в стекло и застывает от воды в камень",
        palette_visible: true,
    },
    ElementMeta {
        id: 18,
        key: "spark",
        name: "Искра",
        category: "Огонь/Ток",
        color: [255, 244, 118],
        color_jitter: 20,
        kind: ElementKind::Energy,
        density: -5,
        blast_resistance: 0.0,
        acid_resistance: 255,
        default_temp: 320.0,
        description: "Пульс тока! Бежит по металлу и поджигает взрывчатку",
        palette_visible: true,
    },
    ElementMeta {
        id: 19,
        key: "thermite",
        name: "Термит",
        category: "Взрывчатка",
        color: [164, 70, 52],
        color_jitter: 16,
        kind: ElementKind::Powder,
        density: 68,
        blast_resistance: 0.35,
        acid_resistance: 80,
        default_temp: 22.0,
        description: "При поджоге прожигает металл и камень насквозь!",
        palette_visible: true,
    },
    ElementMeta {
        id: 20,
        key: "ice",
        name: "Лёд",
        category: "Твёрдые",
        color: [148, 214, 248],
        color_jitter: 14,
        kind: ElementKind::Solid,
        density: 88,
        blast_resistance: 0.28,
        acid_resistance: 40,
        default_temp: -18.0,
        description: "Тает в воду от тепла, охлаждает лаву",
        palette_visible: true,
    },
    ElementMeta {
        id: 21,
        key: "plant",
        name: "Трава",
        category: "Твёрдые",
        color: [72, 168, 68],
        color_jitter: 22,
        kind: ElementKind::Solid,
        density: 75,
        blast_resistance: 0.14,
        acid_resistance: 18,
        default_temp: 22.0,
        description: "Растёт от воды, быстро вспыхивает",
        palette_visible: true,
    },
    ElementMeta {
        id: 22,
        key: "ash",
        name: "Пепел",
        category: "Сыпучие",
        color: [112, 108, 104],
        color_jitter: 16,
        kind: ElementKind::Powder,
        density: 42,
        blast_resistance: 0.08,
        acid_resistance: 18,
        default_temp: 45.0,
        description: "Остаётся после сгорания дерева и травы",
        palette_visible: false,
    },
    ElementMeta {
        id: 23,
        key: "coal",
        name: "Уголь",
        category: "Сыпучие",
        color: [44, 44, 48],
        color_jitter: 10,
        kind: ElementKind::Powder,
        density: 58,
        blast_resistance: 0.25,
        acid_resistance: 60,
        default_temp: 22.0,
        description: "Тлеет долго и выделяет сильный жар",
        palette_visible: true,
    },
    ElementMeta {
        id: 24,
        key: "molten_metal",
        name: "Расплав",
        category: "Огонь/Ток",
        color: [255, 166, 62],
        color_jitter: 22,
        kind: ElementKind::Liquid,
        density: 74,
        blast_resistance: 0.3,
        acid_resistance: 100,
        default_temp: 1550.0,
        description: "Расплавленный металл. Застывает обратно в металл",
        palette_visible: false,
    },
    ElementMeta {
        id: 25,
        key: "clone",
        name: "Клон",
        category: "Особые",
        color: [204, 128, 232],
        color_jitter: 10,
        kind: ElementKind::Solid,
        density: 120,
        blast_resistance: 0.99,
        acid_resistance: 255,
        default_temp: 22.0,
        description: "Бесконечно копирует первый коснувшийся материал",
        palette_visible: true,
    },
    ElementMeta {
        id: 26,
        key: "void",
        name: "Слив",
        category: "Особые",
        color: [22, 14, 28],
        color_jitter: 4,
        kind: ElementKind::Solid,
        density: 120,
        blast_resistance: 1.0,
        acid_resistance: 255,
        default_temp: 22.0,
        description: "Поглощает всё, что касается его",
        palette_visible: true,
    },
    ElementMeta {
        id: 27,
        key: "tnt",
        name: "TNT",
        category: "Взрывчатка",
        color: [204, 48, 42],
        color_jitter: 14,
        kind: ElementKind::Solid,
        density: 86,
        blast_resistance: 0.08,
        acid_resistance: 45,
        default_temp: 22.0,
        description: "Мощнейший динамит! Цепная детонация и осколки",
        palette_visible: true,
    },
    ElementMeta {
        id: 28,
        key: "ln2",
        name: "Азот",
        category: "Жидкости",
        color: [122, 224, 255],
        color_jitter: 14,
        kind: ElementKind::Liquid,
        density: 26,
        blast_resistance: 0.1,
        acid_resistance: 200,
        default_temp: -196.0,
        description: "Жидкий азот (-196°C). Мгновенно морозит воду и лаву",
        palette_visible: true,
    },
    ElementMeta {
        id: 29,
        key: "salt",
        name: "Соль",
        category: "Сыпучие",
        color: [236, 238, 244],
        color_jitter: 10,
        kind: ElementKind::Powder,
        density: 56,
        blast_resistance: 0.2,
        acid_resistance: 25,
        default_temp: 22.0,
        description: "Растворяется в воде (рассол) и топит лёд",
        palette_visible: true,
    },
    ElementMeta {
        id: 30,
        key: "salt_water",
        name: "Рассол",
        category: "Жидкости",
        color: [62, 168, 212],
        color_jitter: 12,
        kind: ElementKind::Liquid,
        density: 33,
        blast_resistance: 0.15,
        acid_resistance: 25,
        default_temp: 18.0,
        description: "Солёная вода. Отлично проводит ток, при кипении оставляет соль",
        palette_visible: true,
    },
    ElementMeta {
        id: 31,
        key: "battery",
        name: "Батарея",
        category: "Огонь/Ток",
        color: [128, 98, 238],
        color_jitter: 10,
        kind: ElementKind::Solid,
        density: 120,
        blast_resistance: 0.72,
        acid_resistance: 80,
        default_temp: 24.0,
        description: "Постоянно даёт импульсы тока в металл, воду и ртуть",
        palette_visible: true,
    },
    ElementMeta {
        id: 32,
        key: "firework",
        name: "Салют",
        category: "Взрывчатка",
        color: [248, 86, 162],
        color_jitter: 22,
        kind: ElementKind::Powder,
        density: 52,
        blast_resistance: 0.05,
        acid_resistance: 20,
        default_temp: 22.0,
        description: "При поджоге взлетает ракетой и взрывается цветным салютом!",
        palette_visible: true,
    },
    ElementMeta {
        id: 33,
        key: "napalm",
        name: "Напалм",
        category: "Взрывчатка",
        color: [176, 86, 26],
        color_jitter: 16,
        kind: ElementKind::Liquid,
        density: 42,
        blast_resistance: 0.08,
        acid_resistance: 60,
        default_temp: 22.0,
        description: "Густая липкая горючая смесь. Горит очень долго и жарко",
        palette_visible: true,
    },
    ElementMeta {
        id: 34,
        key: "mercury",
        name: "Ртуть",
        category: "Жидкости",
        color: [192, 200, 212],
        color_jitter: 12,
        kind: ElementKind::Liquid,
        density: 85,
        blast_resistance: 0.35,
        acid_resistance: 180,
        default_temp: 22.0,
        description: "Сверхтяжёлый жидкий металл. Проводит ток и тепло!",
        palette_visible: true,
    },
    ElementMeta {
        id: 35,
        key: "cloud",
        name: "Облако",
        category: "Особые",
        color: [226, 234, 246],
        color_jitter: 12,
        kind: ElementKind::Gas,
        density: -12,
        blast_resistance: 0.0,
        acid_resistance: 255,
        default_temp: 10.0,
        description: "Небесное облако: идёт дождь, от тока бьёт молнией!",
        palette_visible: true,
    },
    // --- Metals & Alloys (36..=51) ---
    ElementMeta {
        id: 36,
        key: "copper",
        name: "Медь",
        category: "Металлы",
        color: [198, 118, 68],
        color_jitter: 14,
        kind: ElementKind::Solid,
        density: 122,
        blast_resistance: 0.84,
        acid_resistance: 75,
        default_temp: 22.0,
        description: "Отлично проводит тепло и ток. +Олово=Бронза, +Цинк=Латунь, +Золото=Электрум",
        palette_visible: true,
    },
    ElementMeta {
        id: 37,
        key: "tin",
        name: "Олово",
        category: "Металлы",
        color: [194, 202, 206],
        color_jitter: 10,
        kind: ElementKind::Solid,
        density: 112,
        blast_resistance: 0.56,
        acid_resistance: 55,
        default_temp: 22.0,
        description: "Легко плавится (232°C)! Сплав с медью даёт Бронзу",
        palette_visible: true,
    },
    ElementMeta {
        id: 38,
        key: "zinc",
        name: "Цинк",
        category: "Металлы",
        color: [148, 168, 186],
        color_jitter: 12,
        kind: ElementKind::Solid,
        density: 114,
        blast_resistance: 0.62,
        acid_resistance: 48,
        default_temp: 22.0,
        description: "Плавится при 420°C. Сплав с медью даёт Латунь",
        palette_visible: true,
    },
    ElementMeta {
        id: 39,
        key: "gold",
        name: "Золото",
        category: "Металлы",
        color: [242, 200, 56],
        color_jitter: 14,
        kind: ElementKind::Solid,
        density: 132,
        blast_resistance: 0.78,
        acid_resistance: 255,
        default_temp: 22.0,
        description: "Не боится кислоты! С медью плавится в сверхпроводящий Электрум",
        palette_visible: true,
    },
    ElementMeta {
        id: 40,
        key: "bronze",
        name: "Бронза",
        category: "Металлы",
        color: [188, 134, 62],
        color_jitter: 12,
        kind: ElementKind::Solid,
        density: 126,
        blast_resistance: 0.90,
        acid_resistance: 110,
        default_temp: 22.0,
        description: "Сплав меди и олова. Стойкий к кислоте и ржавчине",
        palette_visible: true,
    },
    ElementMeta {
        id: 41,
        key: "brass",
        name: "Латунь",
        category: "Металлы",
        color: [222, 186, 86],
        color_jitter: 12,
        kind: ElementKind::Solid,
        density: 124,
        blast_resistance: 0.87,
        acid_resistance: 92,
        default_temp: 22.0,
        description: "Сплав меди и цинка. Отлично проводит тепло и ток",
        palette_visible: true,
    },
    ElementMeta {
        id: 42,
        key: "steel",
        name: "Сталь",
        category: "Металлы",
        color: [108, 122, 142],
        color_jitter: 10,
        kind: ElementKind::Solid,
        density: 130,
        blast_resistance: 0.96,
        acid_resistance: 130,
        default_temp: 22.0,
        description: "Сверхпрочный сплав металла с углём! Выдерживает мощные взрывы",
        palette_visible: true,
    },
    ElementMeta {
        id: 43,
        key: "electrum",
        name: "Электрум",
        category: "Металлы",
        color: [244, 232, 138],
        color_jitter: 12,
        kind: ElementKind::Solid,
        density: 130,
        blast_resistance: 0.84,
        acid_resistance: 195,
        default_temp: 22.0,
        description: "Сплав золота и меди. Идеальный проводник для схем и логики!",
        palette_visible: true,
    },
    ElementMeta {
        id: 44,
        key: "molten_copper",
        name: "Р. медь",
        category: "Металлы",
        color: [255, 138, 46],
        color_jitter: 18,
        kind: ElementKind::Liquid,
        density: 78,
        blast_resistance: 0.3,
        acid_resistance: 100,
        default_temp: 1260.0,
        description: "Расплавленная медь",
        palette_visible: false,
    },
    ElementMeta {
        id: 45,
        key: "molten_tin",
        name: "Р. олово",
        category: "Металлы",
        color: [212, 220, 228],
        color_jitter: 14,
        kind: ElementKind::Liquid,
        density: 72,
        blast_resistance: 0.25,
        acid_resistance: 80,
        default_temp: 340.0,
        description: "Расплавленное олово",
        palette_visible: false,
    },
    ElementMeta {
        id: 46,
        key: "molten_zinc",
        name: "Р. цинк",
        category: "Металлы",
        color: [176, 198, 218],
        color_jitter: 14,
        kind: ElementKind::Liquid,
        density: 73,
        blast_resistance: 0.26,
        acid_resistance: 75,
        default_temp: 520.0,
        description: "Расплавленный цинк",
        palette_visible: false,
    },
    ElementMeta {
        id: 47,
        key: "molten_gold",
        name: "Р. золото",
        category: "Металлы",
        color: [255, 222, 72],
        color_jitter: 18,
        kind: ElementKind::Liquid,
        density: 92,
        blast_resistance: 0.32,
        acid_resistance: 255,
        default_temp: 1220.0,
        description: "Расплавленное золото",
        palette_visible: false,
    },
    ElementMeta {
        id: 48,
        key: "molten_bronze",
        name: "Р. бронза",
        category: "Металлы",
        color: [248, 174, 58],
        color_jitter: 18,
        kind: ElementKind::Liquid,
        density: 80,
        blast_resistance: 0.32,
        acid_resistance: 130,
        default_temp: 1120.0,
        description: "Расплавленная бронза (медь + олово)",
        palette_visible: false,
    },
    ElementMeta {
        id: 49,
        key: "molten_brass",
        name: "Р. латунь",
        category: "Металлы",
        color: [255, 216, 84],
        color_jitter: 16,
        kind: ElementKind::Liquid,
        density: 79,
        blast_resistance: 0.31,
        acid_resistance: 110,
        default_temp: 1080.0,
        description: "Расплавленная латунь (медь + цинк)",
        palette_visible: false,
    },
    ElementMeta {
        id: 50,
        key: "molten_steel",
        name: "Р. сталь",
        category: "Металлы",
        color: [255, 194, 118],
        color_jitter: 18,
        kind: ElementKind::Liquid,
        density: 86,
        blast_resistance: 0.4,
        acid_resistance: 160,
        default_temp: 1620.0,
        description: "Расплавленная сталь (металл + уголь)",
        palette_visible: false,
    },
    ElementMeta {
        id: 51,
        key: "molten_electrum",
        name: "Р. электр.",
        category: "Металлы",
        color: [255, 246, 152],
        color_jitter: 16,
        kind: ElementKind::Liquid,
        density: 88,
        blast_resistance: 0.35,
        acid_resistance: 210,
        default_temp: 1180.0,
        description: "Расплавленный электрум (золото + медь)",
        palette_visible: false,
    },
    // --- Electronics & Logic Gates (52..=60) ---
    ElementMeta {
        id: 52,
        key: "wire",
        name: "Провод",
        category: "Логика",
        color: [56, 132, 154],
        color_jitter: 8,
        kind: ElementKind::Solid,
        density: 118,
        blast_resistance: 0.72,
        acid_resistance: 180,
        default_temp: 22.0,
        description: "Сигнальный провод для логики и электрики (не плавится!)",
        palette_visible: true,
    },
    ElementMeta {
        id: 53,
        key: "switch",
        name: "Тумблер",
        category: "Логика",
        color: [168, 52, 64],
        color_jitter: 6,
        kind: ElementKind::Solid,
        density: 120,
        blast_resistance: 0.85,
        acid_resistance: 200,
        default_temp: 22.0,
        description: "Нажми «Огонь»/«Клик» по тумблеру, чтобы переключить ВКЛ/ВЫКЛ!",
        palette_visible: true,
    },
    ElementMeta {
        id: 54,
        key: "lamp",
        name: "Лампа",
        category: "Логика",
        color: [122, 114, 78],
        color_jitter: 6,
        kind: ElementKind::Solid,
        density: 110,
        blast_resistance: 0.52,
        acid_resistance: 210,
        default_temp: 22.0,
        description: "Ярко светится при подаче сигнала или тока",
        palette_visible: true,
    },
    ElementMeta {
        id: 55,
        key: "node_and",
        name: "И (AND)",
        category: "Логика",
        color: [44, 118, 224],
        color_jitter: 6,
        kind: ElementKind::Solid,
        density: 120,
        blast_resistance: 0.86,
        acid_resistance: 220,
        default_temp: 22.0,
        description: "Логическое И: выход = 1 только если все входы (≥2) включены",
        palette_visible: true,
    },
    ElementMeta {
        id: 56,
        key: "node_or",
        name: "ИЛИ (OR)",
        category: "Логика",
        color: [44, 176, 134],
        color_jitter: 6,
        kind: ElementKind::Solid,
        density: 120,
        blast_resistance: 0.86,
        acid_resistance: 220,
        default_temp: 22.0,
        description: "Логическое ИЛИ: выход = 1 если хотя бы один вход включён",
        palette_visible: true,
    },
    ElementMeta {
        id: 57,
        key: "node_not",
        name: "НЕ (NOT)",
        category: "Логика",
        color: [204, 74, 118],
        color_jitter: 6,
        kind: ElementKind::Solid,
        density: 120,
        blast_resistance: 0.86,
        acid_resistance: 220,
        default_temp: 22.0,
        description: "Инвертор НЕ: выдаёт 1 когда вход выключен, и 0 когда включён",
        palette_visible: true,
    },
    ElementMeta {
        id: 58,
        key: "node_xor",
        name: "XOR",
        category: "Логика",
        color: [164, 88, 224],
        color_jitter: 6,
        kind: ElementKind::Solid,
        density: 120,
        blast_resistance: 0.86,
        acid_resistance: 220,
        default_temp: 22.0,
        description: "Исключающее ИЛИ: выход = 1 при нечётном числе активных входов",
        palette_visible: true,
    },
    ElementMeta {
        id: 59,
        key: "node_diode",
        name: "Диод",
        category: "Логика",
        color: [224, 148, 42],
        color_jitter: 6,
        kind: ElementKind::Solid,
        density: 120,
        blast_resistance: 0.86,
        acid_resistance: 220,
        default_temp: 22.0,
        description: "Пропускает сигнал только в одну сторону (по стрелке)",
        palette_visible: true,
    },
    ElementMeta {
        id: 60,
        key: "node_latch",
        name: "Триггер",
        category: "Логика",
        color: [216, 104, 52],
        color_jitter: 6,
        kind: ElementKind::Solid,
        density: 120,
        blast_resistance: 0.86,
        acid_resistance: 220,
        default_temp: 22.0,
        description: "T-триггер (память): переключает состояние при каждом новом импульсе",
        palette_visible: true,
    },
];
