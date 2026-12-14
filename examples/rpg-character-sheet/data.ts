export interface AttributeEntry {
  readonly abbr: string;
  readonly name: string;
  readonly base: number;
  readonly bonus: number;
  readonly capNote: string;
  readonly accent: "crimson" | "cerulean" | "viridian" | "gold" | "ember" | "muted";
}

export interface DefenseEntry {
  readonly label: string;
  readonly flatDef: number;
  readonly baseNeg: number;
  readonly oathNeg: number;
  readonly peakNeg: number;
  readonly group: "physical" | "elemental";
}

export interface ResistanceEntry {
  readonly name: string;
  readonly protects: string;
  readonly value: number;
  readonly maxScale: number;
  readonly color: string;
}

export interface ArmamentEntry {
  readonly slot: string;
  readonly name: string;
  readonly affinity: string;
  readonly skill: string;
  readonly scaling: readonly [string, string, string]; // STR / DEX / FTH
  readonly attackRating: string;
  readonly detail: string;
  readonly weight: number;
}

export interface ArmorEntry {
  readonly slot: string;
  readonly name: string;
  readonly physNeg: string;
  readonly poise: number;
  readonly weight: number;
}

export interface TalismanEntry {
  readonly name: string;
  readonly effect: string;
  readonly weight: number;
  readonly tag: string;
}

export interface IncantationEntry {
  readonly name: string;
  readonly school: string;
  readonly slots: number;
  readonly fp: number;
  readonly reqFth: number;
  readonly role: string;
}

export interface FoeChronicleEntry {
  readonly foe: string;
  readonly domain: string;
  readonly reward: string;
  readonly attempts: string;
  readonly status: "FELLED" | "AWAITING";
}

export const CHARACTER = {
  name: "SERAIAH OF THE CINDER CROWN",
  epithet: "Ashen Sun-Oath Knight  |  Seventh Bell-Bearer of Sol-Vesper",
  origin: "Charred Basilica Vagabond",
  cycle: "NG+1",
  level: 150,
  covenant: "Sigil of the Sundered Sun",
  covenantEffect: "+5 all attributes while ignited; +12% solar incantation potency",
  heldCinders: "482,910",
  nextLevelCinders: "156,740",
  vitals: {
    hp: { current: 1900, max: 1900, note: "60 VIG cap" },
    fp: { current: 158, max: 158, note: "27 MND" },
    stamina: { current: 134, max: 134, note: "33 END" },
  },
  combat: {
    poise: 58,
    poiseNote: "PvE 51+ threshold",
    equipLoad: 59.8,
    maxEquipLoad: 93.2,
    equipPct: "64.2%",
    rollTier: "Med. Load",
    discovery: "112.0",
    memoryUsed: 8,
    memoryTotal: 10,
  },
  flasks: {
    crimson: { charges: 10, upgrade: "+12", restore: "810 HP" },
    cerulean: { charges: 4, upgrade: "+12", restore: "220 FP" },
    physick: {
      tearA: "Opaline Hardtear (+15% Neg.)",
      tearB: "Flame-Shroud Tear (+20% Fire)",
    },
  },
} as const;

// RL 150 exact math: (55+22+28+54+14+9+40+7) - 79 = 229 - 79 = 150
export const ATTRIBUTES: readonly AttributeEntry[] = [
  {
    abbr: "VIG",
    name: "Vigor",
    base: 55,
    bonus: 5,
    capNote: "60 CAP",
    accent: "crimson",
  },
  {
    abbr: "MND",
    name: "Mind",
    base: 22,
    bonus: 5,
    capNote: "158 FP",
    accent: "cerulean",
  },
  {
    abbr: "END",
    name: "Endurance",
    base: 28,
    bonus: 5,
    capNote: "93.2 WT",
    accent: "viridian",
  },
  {
    abbr: "STR",
    name: "Strength",
    base: 54,
    bonus: 5,
    capNote: "2H 88",
    accent: "gold",
  },
  {
    abbr: "DEX",
    name: "Dexterity",
    base: 14,
    bonus: 5,
    capNote: "REQ MET",
    accent: "muted",
  },
  {
    abbr: "INT",
    name: "Intelligence",
    base: 9,
    bonus: 5,
    capNote: "BASE",
    accent: "muted",
  },
  {
    abbr: "FTH",
    name: "Faith",
    base: 40,
    bonus: 5,
    capNote: "45 SEAL",
    accent: "ember",
  },
  {
    abbr: "ARC",
    name: "Arcane",
    base: 7,
    bonus: 5,
    capNote: "BASE",
    accent: "muted",
  },
];

export const DEFENSES: readonly DefenseEntry[] = [
  {
    label: "Physical",
    flatDef: 168,
    baseNeg: 38.4,
    oathNeg: 52.0,
    peakNeg: 64.2,
    group: "physical",
  },
  {
    label: "VS Strike",
    flatDef: 168,
    baseNeg: 36.1,
    oathNeg: 49.6,
    peakNeg: 62.8,
    group: "physical",
  },
  {
    label: "VS Slash",
    flatDef: 168,
    baseNeg: 41.2,
    oathNeg: 54.5,
    peakNeg: 66.1,
    group: "physical",
  },
  {
    label: "VS Pierce",
    flatDef: 168,
    baseNeg: 37.8,
    oathNeg: 51.2,
    peakNeg: 63.4,
    group: "physical",
  },
  {
    label: "Magic",
    flatDef: 132,
    baseNeg: 26.8,
    oathNeg: 37.2,
    peakNeg: 48.5,
    group: "elemental",
  },
  {
    label: "Fire",
    flatDef: 174,
    baseNeg: 34.0,
    oathNeg: 46.2,
    peakNeg: 59.4,
    group: "elemental",
  },
  {
    label: "Lightning",
    flatDef: 146,
    baseNeg: 29.4,
    oathNeg: 41.0,
    peakNeg: 53.2,
    group: "elemental",
  },
  {
    label: "Holy",
    flatDef: 164,
    baseNeg: 39.5,
    oathNeg: 54.0,
    peakNeg: 68.0,
    group: "elemental",
  },
];

export const RESISTANCES: readonly ResistanceEntry[] = [
  {
    name: "Immunity",
    protects: "Poison / Ash Rot",
    value: 342,
    maxScale: 500,
    color: "#699962",
  },
  {
    name: "Robustness",
    protects: "Hemorrhage / Frost",
    value: 418,
    maxScale: 500,
    color: "#C45454",
  },
  {
    name: "Focus",
    protects: "Sleep / Frenzy",
    value: 286,
    maxScale: 500,
    color: "#5C92BA",
  },
  {
    name: "Vitality",
    protects: "Blight Curse",
    value: 314,
    maxScale: 500,
    color: "#D4B26A",
  },
];

export const ARMAMENTS: readonly ArmamentEntry[] = [
  {
    slot: "R1",
    name: "Sun-Split Halberd +25",
    affinity: "Heavy",
    skill: "Cinder Tempest",
    scaling: ["S", "E", "-"],
    attackRating: "768",
    detail: "2H: 841 AR",
    weight: 12.5,
  },
  {
    slot: "R2",
    name: "Gilded Misericorde +25",
    affinity: "Flame Art",
    skill: "Sacred Vow",
    scaling: ["E", "D", "B"],
    attackRating: "524",
    detail: "Crit 140",
    weight: 2.0,
  },
  {
    slot: "L1",
    name: "Basilica Heater Shield +24",
    affinity: "Standard",
    skill: "No Skill",
    scaling: ["D", "-", "-"],
    attackRating: "69 GB",
    detail: "100% Phys",
    weight: 7.5,
  },
  {
    slot: "L2",
    name: "Claw-Cinder Seal +25",
    affinity: "Sacred",
    skill: "Incantations",
    scaling: ["B", "-", "B"],
    attackRating: "318",
    detail: "Hybrid Scale",
    weight: 1.5,
  },
];

export const ARMOR_PIECES: readonly ArmorEntry[] = [
  {
    slot: "HEAD",
    name: "Cinder-Crown Sallet",
    physNeg: "5.2%",
    poise: 9,
    weight: 5.4,
  },
  {
    slot: "CHEST",
    name: "Basilica Fluted Plate",
    physNeg: "17.4%",
    poise: 25,
    weight: 14.8,
  },
  {
    slot: "ARMS",
    name: "Ash-Gilded Gauntlets",
    physNeg: "4.1%",
    poise: 7,
    weight: 3.9,
  },
  {
    slot: "LEGS",
    name: "Charred Basilica Greaves",
    physNeg: "10.6%",
    poise: 17,
    weight: 8.4,
  },
];

export const TALISMANS: readonly TalismanEntry[] = [
  {
    name: "Solar Crest Shard",
    effect: "+15% weapon skill attack power",
    weight: 0.9,
    tag: "OFFENSE",
  },
  {
    name: "Ironclad Sigil +2",
    effect: "+20% physical damage negation",
    weight: 0.8,
    tag: "DEFENSE",
  },
  {
    name: "Cinder Jar Charm",
    effect: "+15% max equip load (93.2 cap)",
    weight: 1.5,
    tag: "MOBILITY",
  },
  {
    name: "Flock's Ember Canvas",
    effect: "+8% incantation spell scaling",
    weight: 0.6,
    tag: "SACRED",
  },
];

export const INCANTATIONS: readonly IncantationEntry[] = [
  {
    name: "Oath of the Sun-Crowned",
    school: "Solar Liturgy",
    slots: 1,
    fp: 47,
    reqFth: 25,
    role: "Aura buff: +15% all DMG, +10% negation (80s)",
  },
  {
    name: "Cinder Within",
    school: "Pyre Flame",
    slots: 1,
    fp: 28,
    reqFth: 15,
    role: "Body buff: +20% Phys & Fire DMG (30s, stacks with Aura)",
  },
  {
    name: "Spear of the First Ember",
    school: "Pyre Flame",
    slots: 2,
    fp: 32,
    reqFth: 36,
    role: "Charged solar javelin; breaks stance at mid-range",
  },
  {
    name: "Vesper Lightning Arc",
    school: "Sky Relic",
    slots: 1,
    fp: 18,
    reqFth: 17,
    role: "Fast punisher against agile bosses & ranged pulls",
  },
  {
    name: "Benediction of the Bell",
    school: "Basilica Rite",
    slots: 1,
    fp: 30,
    reqFth: 24,
    role: "HP regen over time (12 HP/s for 90s) during exploration",
  },
  {
    name: "Ash-Veil Fortification",
    school: "Solar Liturgy",
    slots: 2,
    fp: 34,
    reqFth: 27,
    role: "Boss-phase body buff: +60% Holy/Fire negation (70s)",
  },
];

export const FOE_CHRONICLE: readonly FoeChronicleEntry[] = [
  {
    foe: "Malakor, Warden of the Sundered Bell",
    domain: "Charred Basilica",
    reward: "Bell-Bearer's Remembrance",
    attempts: "4",
    status: "FELLED",
  },
  {
    foe: "Lady Isolde, Ash-Weeping Regent",
    domain: "Gilded Ossuary",
    reward: "Cinder-Crown Sallet",
    attempts: "11",
    status: "FELLED",
  },
  {
    foe: "Veylan, Twin-Blade of the Eclipse",
    domain: "Sunken Observatory",
    reward: "Solar Crest Shard",
    attempts: "19",
    status: "FELLED",
  },
  {
    foe: "Sol-Ignis, Remnant of the First Dawn",
    domain: "Crown of Cinders",
    reward: "First Dawn Great Sigil",
    attempts: "-",
    status: "AWAITING",
  },
];

// Page 2 Chart 1: Weapon Attack Rating & Seal Scaling curves across STR/FTH investment
export const SCALING_CURVE = {
  categories: ["20", "30", "40", "50", "54*", "60", "70", "80", "99"],
  buildIndex: 4, // 54* STR base (81 effective 2H, 88 ignited)
  heavyHalberd2h: [528, 608, 692, 784, 841, 864, 888, 908, 934],
  flameArtHalberd: [466, 542, 624, 718, 748, 774, 804, 828, 856],
  sacredSealIncant: [168, 212, 266, 318, 330, 344, 358, 368, 382],
} as const;

// Page 2 Chart 2: Football Field damage negation ranges (Base -> Oath -> Full Buffed Peak)
export const NEGATION_RANGES = [
  { label: "Holy", low: 39.5, mid: 54.0, high: 68.0, color: "#E0BE6B" },
  { label: "VS Slash", low: 41.2, mid: 54.5, high: 66.1, color: "#D4B26A" },
  { label: "Physical", low: 38.4, mid: 52.0, high: 64.2, color: "#C99F58" },
  { label: "VS Strike", low: 36.1, mid: 49.6, high: 62.8, color: "#B88F4A" },
  { label: "Fire", low: 34.0, mid: 46.2, high: 59.4, color: "#D4793B" },
  { label: "Magic", low: 26.8, mid: 37.2, high: 48.5, color: "#5892BA" },
] as const;

export interface BeltSlotEntry {
  readonly slot: string;
  readonly item: string;
  readonly detail: string;
  readonly accent: string;
}

export interface ArCompositionEntry {
  readonly label: string;
  readonly baseAr: number;
  readonly scalingAr: number;
  readonly buffAr: number;
}

export interface BossMatchupEntry {
  readonly label: string;
  readonly foe: string;
  readonly offenseEdgePct: number;
  readonly armorMitPct: number;
  readonly elemResistPct: number;
  readonly weakTo: string;
  readonly keyResist: string;
  readonly swapNote: string;
}

export const QUICK_BELT: readonly BeltSlotEntry[] = [
  { slot: "BELT 1", item: "Crimson Flask +12", detail: "10 charges | 810 HP", accent: "crimson" },
  { slot: "BELT 2", item: "Cerulean Flask +12", detail: "4 charges | 220 FP", accent: "cerulean" },
  { slot: "BELT 3", item: "Wondrous Physick", detail: "Opaline + Flame Tear", accent: "gold" },
  { slot: "BELT 4", item: "Boiled Cinder Crab", detail: "+20% Phys Neg. (60s)", accent: "ember" },
  {
    slot: "SPIRIT ASH",
    item: "Bell-Warden Oleg +10",
    detail: "100 FP | Heavy Aggro",
    accent: "goldBright",
  },
];

// Page 3 Chart 1: Attack Rating composition (Base + Stat Scaling + Oath/Fire Buffs)
// Base + Scaling strictly reconciles to ARMAMENTS & SCALING_CURVE (841 Heavy 2H, 748 Flame Halberd, 524 Misericorde)
export const AR_COMPOSITION: readonly ArCompositionEntry[] = [
  { label: "Halberd 2H (Full)", baseAr: 340, scalingAr: 501, buffAr: 319 },
  { label: "Halberd 2H (Oath)", baseAr: 340, scalingAr: 501, buffAr: 126 },
  { label: "Flame Halberd (Buff)", baseAr: 255, scalingAr: 493, buffAr: 200 },
  { label: "Halberd 2H (Base)", baseAr: 340, scalingAr: 501, buffAr: 0 },
  { label: "Flame Misericorde", baseAr: 194, scalingAr: 330, buffAr: 142 },
];

// Page 3 Chart 2: Diverging Great Foe matchup modifiers (Build Edge (+) vs. Boss Armor & Elem. Resist (-))
export const BOSS_MATCHUPS: readonly BossMatchupEntry[] = [
  {
    label: "Malakor (Basilica)",
    foe: "Malakor, Sundered Bell",
    offenseEdgePct: 42,
    armorMitPct: -8,
    elemResistPct: -6,
    weakTo: "Fire / Strike",
    keyResist: "Holy (40%)",
    swapNote: "Keep Cinder Within; guard-counter bell slams",
  },
  {
    label: "Isolde (Ossuary)",
    foe: "Lady Isolde, Ash-Weeping",
    offenseEdgePct: 36,
    armorMitPct: -10,
    elemResistPct: -7,
    weakTo: "Flame Art",
    keyResist: "Magic (35%)",
    swapNote: "Solar Crest + Flame-Shroud burst on stagger",
  },
  {
    label: "Veylan (Observatory)",
    foe: "Veylan, Eclipse Blade",
    offenseEdgePct: 34,
    armorMitPct: -13,
    elemResistPct: -10,
    weakTo: "Poise / Pierce",
    keyResist: "Lightning (45%)",
    swapNote: "2H running R1 poise break -> Misericorde crit",
  },
  {
    label: "Sol-Ignis (Phase I)",
    foe: "Sol-Ignis — Phase I",
    offenseEdgePct: 32,
    armorMitPct: -18,
    elemResistPct: -18,
    weakTo: "Pure Physical",
    keyResist: "Fire / Holy (60%)",
    swapNote: "Stay Heavy 2H (pure Phys); hold Physick for Ph. II",
  },
  {
    label: "Sol-Ignis (Phase II)",
    foe: "Sol-Ignis — Phase II",
    offenseEdgePct: 20,
    armorMitPct: -20,
    elemResistPct: -24,
    weakTo: "Stance Breaks",
    keyResist: "Solar / Fire (80%)",
    swapNote: "Swap Cinder Within -> Ash-Veil (+60% Holy/Fire neg.)",
  },
];
