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
}

impl Element {
    pub const COUNT: usize = 27;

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
        matches!(self, Element::Metal | Element::MoltenMetal | Element::Water)
    }

    #[inline]
    pub fn is_explosive(self) -> bool {
        matches!(self, Element::Gunpowder | Element::Nitro | Element::C4)
    }

    #[inline]
    pub fn is_acid_proof(self) -> bool {
        matches!(
            self,
            Element::Empty | Element::Acid | Element::Glass | Element::Clone | Element::Void
        )
    }

    #[inline]
    #[allow(dead_code)]
    pub fn is_hot_source(self) -> bool {
        matches!(self, Element::Fire | Element::Lava | Element::Thermite | Element::MoltenMetal)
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
        category: "Твёрдые",
        color: [152, 166, 182],
        color_jitter: 12,
        kind: ElementKind::Solid,
        density: 120,
        blast_resistance: 0.88,
        acid_resistance: 65,
        default_temp: 22.0,
        description: "Проводит искры (ток) и тепло, плавится от термита",
        palette_visible: true,
    },
    ElementMeta {
        id: 6,
        key: "rust",
        name: "Ржавчина",
        category: "Твёрдые",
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
];
