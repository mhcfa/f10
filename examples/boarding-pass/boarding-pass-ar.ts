import {
  assetFile,
  box,
  builtDocument,
  document,
  flex,
  fontDir,
  fr,
  grid,
  hRule,
  image,
  layer,
  layerItem,
  linearGradient,
  page,
  row,
  span,
  spring,
  stack,
  text,
  theme,
  vRule,
} from "f10-engine";
import type { BuiltDocument, FillInput, NodeSpec } from "f10-engine";

// ── Physical Print Trim Sizes ────────────────────────────────────────────────
// Standard IATA ATB2 boarding pass: 8.0" x 3.25" = 576 x 234pt
const ATB2_SIZE = { width: 576, height: 234 } as const;
// Standard airport checked-luggage tag: 2.5" x 7.0" = 180 x 504pt
const BAG_TAG_SIZE = { width: 180, height: 504 } as const;

const MAIN_COUPON_WIDTH = 415.5;
const PERF_WEIGHT = 0.75;
const NOTCH_LEFT = MAIN_COUPON_WIDTH + PERF_WEIGHT / 2 - 8;

// ── Fonts shared across all themes ───────────────────────────────────────────
const BILINGUAL_FONTS = {
  sans: ["Instrument Sans", "Noto Sans Arabic"],
  mono: ["JetBrains Mono", "Noto Sans Arabic"],
  kufi: ["Noto Kufi Arabic", "Instrument Sans"],
  arabic: ["Noto Sans Arabic", "Instrument Sans"],
} as const;

// ── Theme 1: Obsidian & Champagne Gold (First Class) ─────────────────────────
const obsidianFirst = theme({
  colors: {
    canvas: "#0E1218",
    headerBg: "#121720",
    surface: "#171E28",
    surfaceDeep: "#0B0E13",
    accent: "#D8B572",
    accentBright: "#F1DCB0",
    accentDim: "#7A643C",
    accentSoft: "#221D15",
    ink: "#F6F2E9",
    muted: "#9BA4B2",
    subtle: "#6A7382",
    rule: "#2A3240",
    perfRule: "#6D5B3A",
    barcodePaper: "#FBF8F1",
    badgeInk: "#0E1218",
    white: "#FFFFFF",
  },
  fonts: BILINGUAL_FONTS,
  textStyles: {
    brandEn: {
      fontRole: "sans",
      size: 8.6,
      weight: 700,
      leading: 10.5,
      color: "accentBright",
      letterSpacing: 1.8,
    },
    brandSubEn: {
      fontRole: "sans",
      size: 5.5,
      weight: 600,
      leading: 7.5,
      color: "muted",
      letterSpacing: 1.2,
    },
    brandAr: {
      fontRole: "kufi",
      size: 11.5,
      weight: 700,
      leading: 15,
      color: "accentBright",
    },
    brandSubAr: {
      fontRole: "arabic",
      size: 6.4,
      weight: 400,
      leading: 9.2,
      color: "muted",
    },
    cabinBadgeEn: {
      fontRole: "sans",
      size: 6.8,
      weight: 700,
      leading: 8.8,
      color: "badgeInk",
      letterSpacing: 1.3,
    },
    cabinBadgeAr: {
      fontRole: "kufi",
      size: 7.4,
      weight: 700,
      leading: 10.5,
      color: "badgeInk",
    },
    iataCode: {
      fontRole: "sans",
      size: 25,
      weight: 700,
      leading: 25.5,
      color: "ink",
      letterSpacing: 0.6,
    },
    cityEn: {
      fontRole: "sans",
      size: 6.2,
      weight: 600,
      leading: 8.2,
      color: "muted",
      letterSpacing: 0.5,
    },
    cityAr: {
      fontRole: "kufi",
      size: 7.2,
      weight: 400,
      leading: 10.5,
      color: "accent",
    },
    duration: {
      fontRole: "mono",
      size: 6.2,
      weight: 600,
      leading: 8.4,
      color: "accentBright",
      tnum: true,
    },
    aircraftMeta: {
      fontRole: "sans",
      size: 5.6,
      weight: 500,
      leading: 7.6,
      color: "subtle",
      letterSpacing: 0.7,
    },
    labelEn: {
      fontRole: "sans",
      size: 5.1,
      weight: 600,
      leading: 7.2,
      color: "subtle",
      letterSpacing: 0.75,
    },
    labelAr: {
      fontRole: "arabic",
      size: 6.0,
      weight: 400,
      leading: 8.4,
      color: "muted",
    },
    passengerEn: {
      fontRole: "sans",
      size: 8.8,
      weight: 700,
      leading: 10.8,
      color: "ink",
      letterSpacing: 0.35,
    },
    passengerAr: {
      fontRole: "arabic",
      size: 8.2,
      weight: 700,
      leading: 11.4,
      color: "accentBright",
    },
    monoValue: {
      fontRole: "mono",
      size: 9.8,
      weight: 700,
      leading: 12,
      color: "ink",
      tnum: true,
    },
    monoAccent: {
      fontRole: "mono",
      size: 10.6,
      weight: 700,
      leading: 12.6,
      color: "accentBright",
      tnum: true,
    },
    tileValue: {
      fontRole: "mono",
      size: 10.4,
      weight: 700,
      leading: 12.2,
      color: "ink",
      tnum: true,
    },
    tileValueAccent: {
      fontRole: "mono",
      size: 11.4,
      weight: 700,
      leading: 13.0,
      color: "accentBright",
      tnum: true,
    },
    tileSub: {
      fontRole: "sans",
      size: 5.0,
      weight: 600,
      leading: 6.8,
      color: "accent",
      letterSpacing: 0.55,
    },
    noticeAr: {
      fontRole: "arabic",
      size: 6.4,
      weight: 400,
      leading: 9.4,
      color: "ink",
    },
    noticeEn: {
      fontRole: "sans",
      size: 5.2,
      weight: 500,
      leading: 7.2,
      color: "muted",
      letterSpacing: 0.3,
    },
    ticketMono: {
      fontRole: "mono",
      size: 5.4,
      weight: 500,
      leading: 7.4,
      color: "subtle",
      tnum: true,
    },
    stubIata: {
      fontRole: "sans",
      size: 13.5,
      weight: 700,
      leading: 15,
      color: "ink",
      letterSpacing: 0.4,
    },
    stubFlight: {
      fontRole: "mono",
      size: 7.8,
      weight: 700,
      leading: 9.5,
      color: "accentBright",
      tnum: true,
    },
    stubPaxEn: {
      fontRole: "sans",
      size: 6.8,
      weight: 700,
      leading: 8.8,
      color: "ink",
      letterSpacing: 0.25,
    },
    stubPaxAr: {
      fontRole: "arabic",
      size: 7.2,
      weight: 700,
      leading: 10.2,
      color: "accent",
    },
    stubSeat: {
      fontRole: "mono",
      size: 13.5,
      weight: 700,
      leading: 15,
      color: "accentBright",
      tnum: true,
    },
    stubVal: {
      fontRole: "mono",
      size: 8.6,
      weight: 700,
      leading: 10.6,
      color: "ink",
      tnum: true,
    },
    stubCaptionEn: {
      fontRole: "sans",
      size: 5.2,
      weight: 700,
      leading: 7.0,
      color: "accent",
      letterSpacing: 0.9,
    },
    stubCaptionAr: {
      fontRole: "arabic",
      size: 6.5,
      weight: 700,
      leading: 9.2,
      color: "ink",
    },
    stubMetaMono: {
      fontRole: "mono",
      size: 5.6,
      weight: 600,
      leading: 7.6,
      color: "muted",
      tnum: true,
    },
  },
});

// ── Theme 2: Alabaster & Gulf Emerald (Voyager Main Coupon) ──────────────────
const alabasterVoyager = theme({
  colors: {
    canvas: "#FBF8F2",
    headerBg: "#F4EFE4",
    surface: "#F2ECE0",
    surfaceDeep: "#E9E1D2",
    accent: "#0E4D3E",
    accentBright: "#0A3A2F",
    accentDim: "#B9853A",
    accentSoft: "#E6F0EC",
    ink: "#12211C",
    muted: "#4F615B",
    subtle: "#73847E",
    rule: "#D5DDD9",
    perfRule: "#8EA19A",
    barcodePaper: "#FFFFFF",
    badgeInk: "#FBF8F2",
    white: "#FFFFFF",
  },
  fonts: BILINGUAL_FONTS,
  textStyles: {
    brandEn: {
      fontRole: "sans",
      size: 8.6,
      weight: 700,
      leading: 10.5,
      color: "accent",
      letterSpacing: 1.8,
    },
    brandSubEn: {
      fontRole: "sans",
      size: 5.5,
      weight: 600,
      leading: 7.5,
      color: "muted",
      letterSpacing: 1.2,
    },
    brandAr: {
      fontRole: "kufi",
      size: 11.5,
      weight: 700,
      leading: 15,
      color: "accent",
    },
    brandSubAr: {
      fontRole: "arabic",
      size: 6.4,
      weight: 400,
      leading: 9.2,
      color: "muted",
    },
    cabinBadgeEn: {
      fontRole: "sans",
      size: 6.8,
      weight: 700,
      leading: 8.8,
      color: "badgeInk",
      letterSpacing: 1.3,
    },
    cabinBadgeAr: {
      fontRole: "kufi",
      size: 7.4,
      weight: 700,
      leading: 10.5,
      color: "badgeInk",
    },
    iataCode: {
      fontRole: "sans",
      size: 25,
      weight: 700,
      leading: 25.5,
      color: "ink",
      letterSpacing: 0.6,
    },
    cityEn: {
      fontRole: "sans",
      size: 6.2,
      weight: 600,
      leading: 8.2,
      color: "muted",
      letterSpacing: 0.5,
    },
    cityAr: {
      fontRole: "kufi",
      size: 7.2,
      weight: 400,
      leading: 10.5,
      color: "accent",
    },
    duration: {
      fontRole: "mono",
      size: 6.2,
      weight: 600,
      leading: 8.4,
      color: "accent",
      tnum: true,
    },
    aircraftMeta: {
      fontRole: "sans",
      size: 5.6,
      weight: 500,
      leading: 7.6,
      color: "subtle",
      letterSpacing: 0.7,
    },
    labelEn: {
      fontRole: "sans",
      size: 5.1,
      weight: 600,
      leading: 7.2,
      color: "subtle",
      letterSpacing: 0.75,
    },
    labelAr: {
      fontRole: "arabic",
      size: 6.0,
      weight: 400,
      leading: 8.4,
      color: "muted",
    },
    passengerEn: {
      fontRole: "sans",
      size: 8.8,
      weight: 700,
      leading: 10.8,
      color: "ink",
      letterSpacing: 0.35,
    },
    passengerAr: {
      fontRole: "arabic",
      size: 8.2,
      weight: 700,
      leading: 11.4,
      color: "accent",
    },
    monoValue: {
      fontRole: "mono",
      size: 9.8,
      weight: 700,
      leading: 12,
      color: "ink",
      tnum: true,
    },
    monoAccent: {
      fontRole: "mono",
      size: 10.6,
      weight: 700,
      leading: 12.6,
      color: "accent",
      tnum: true,
    },
    tileValue: {
      fontRole: "mono",
      size: 10.4,
      weight: 700,
      leading: 12.2,
      color: "ink",
      tnum: true,
    },
    tileValueAccent: {
      fontRole: "mono",
      size: 11.4,
      weight: 700,
      leading: 13.0,
      color: "accent",
      tnum: true,
    },
    tileSub: {
      fontRole: "sans",
      size: 5.0,
      weight: 600,
      leading: 6.8,
      color: "accentDim",
      letterSpacing: 0.55,
    },
    noticeAr: {
      fontRole: "arabic",
      size: 6.4,
      weight: 400,
      leading: 9.4,
      color: "ink",
    },
    noticeEn: {
      fontRole: "sans",
      size: 5.2,
      weight: 500,
      leading: 7.2,
      color: "muted",
      letterSpacing: 0.3,
    },
    ticketMono: {
      fontRole: "mono",
      size: 5.4,
      weight: 500,
      leading: 7.4,
      color: "subtle",
      tnum: true,
    },
    stubIata: {
      fontRole: "sans",
      size: 13.5,
      weight: 700,
      leading: 15,
      color: "ink",
      letterSpacing: 0.4,
    },
    stubFlight: {
      fontRole: "mono",
      size: 7.8,
      weight: 700,
      leading: 9.5,
      color: "accent",
      tnum: true,
    },
    stubPaxEn: {
      fontRole: "sans",
      size: 6.8,
      weight: 700,
      leading: 8.8,
      color: "ink",
      letterSpacing: 0.25,
    },
    stubPaxAr: {
      fontRole: "arabic",
      size: 7.2,
      weight: 700,
      leading: 10.2,
      color: "accent",
    },
    stubSeat: {
      fontRole: "mono",
      size: 13.5,
      weight: 700,
      leading: 15,
      color: "accent",
      tnum: true,
    },
    stubVal: {
      fontRole: "mono",
      size: 8.6,
      weight: 700,
      leading: 10.6,
      color: "ink",
      tnum: true,
    },
    stubCaptionEn: {
      fontRole: "sans",
      size: 5.2,
      weight: 700,
      leading: 7.0,
      color: "accent",
      letterSpacing: 0.9,
    },
    stubCaptionAr: {
      fontRole: "arabic",
      size: 6.5,
      weight: 700,
      leading: 9.2,
      color: "ink",
    },
    stubMetaMono: {
      fontRole: "mono",
      size: 5.6,
      weight: 600,
      leading: 7.6,
      color: "muted",
      tnum: true,
    },
  },
});

// ── Theme 3: Deep Gulf Emerald Scoped Stub (demonstrates box.theme switch) ───
const emeraldStub = theme({
  colors: {
    canvas: "#0C3D31",
    headerBg: "#092F26",
    surface: "#124C3E",
    surfaceDeep: "#07261E",
    accent: "#DFBC78",
    accentBright: "#F4DEB0",
    accentDim: "#8D7544",
    accentSoft: "#185647",
    ink: "#F7F3EA",
    muted: "#A6C4BA",
    subtle: "#7CA297",
    rule: "#236252",
    perfRule: "#8EA19A",
    barcodePaper: "#FFFFFF",
    badgeInk: "#092F26",
    white: "#FFFFFF",
  },
  fonts: BILINGUAL_FONTS,
  textStyles: {
    brandEn: {
      fontRole: "sans",
      size: 8.6,
      weight: 700,
      leading: 10.5,
      color: "accentBright",
      letterSpacing: 1.8,
    },
    brandSubEn: {
      fontRole: "sans",
      size: 5.5,
      weight: 600,
      leading: 7.5,
      color: "muted",
      letterSpacing: 1.2,
    },
    brandAr: {
      fontRole: "kufi",
      size: 11.5,
      weight: 700,
      leading: 15,
      color: "accentBright",
    },
    brandSubAr: {
      fontRole: "arabic",
      size: 6.4,
      weight: 400,
      leading: 9.2,
      color: "muted",
    },
    cabinBadgeEn: {
      fontRole: "sans",
      size: 6.6,
      weight: 700,
      leading: 8.5,
      color: "badgeInk",
      letterSpacing: 1.15,
    },
    cabinBadgeAr: {
      fontRole: "kufi",
      size: 7.2,
      weight: 700,
      leading: 10.2,
      color: "badgeInk",
    },
    iataCode: {
      fontRole: "sans",
      size: 25,
      weight: 700,
      leading: 25.5,
      color: "ink",
      letterSpacing: 0.6,
    },
    cityEn: {
      fontRole: "sans",
      size: 6.2,
      weight: 600,
      leading: 8.2,
      color: "muted",
      letterSpacing: 0.5,
    },
    cityAr: {
      fontRole: "kufi",
      size: 7.2,
      weight: 400,
      leading: 10.5,
      color: "accent",
    },
    duration: {
      fontRole: "mono",
      size: 6.2,
      weight: 600,
      leading: 8.4,
      color: "accentBright",
      tnum: true,
    },
    aircraftMeta: {
      fontRole: "sans",
      size: 5.6,
      weight: 500,
      leading: 7.6,
      color: "subtle",
      letterSpacing: 0.7,
    },
    labelEn: {
      fontRole: "sans",
      size: 5.0,
      weight: 600,
      leading: 7.0,
      color: "subtle",
      letterSpacing: 0.7,
    },
    labelAr: {
      fontRole: "arabic",
      size: 5.8,
      weight: 400,
      leading: 8.0,
      color: "muted",
    },
    passengerEn: {
      fontRole: "sans",
      size: 8.8,
      weight: 700,
      leading: 10.8,
      color: "ink",
      letterSpacing: 0.35,
    },
    passengerAr: {
      fontRole: "arabic",
      size: 8.2,
      weight: 700,
      leading: 11.4,
      color: "accentBright",
    },
    monoValue: {
      fontRole: "mono",
      size: 9.8,
      weight: 700,
      leading: 12,
      color: "ink",
      tnum: true,
    },
    monoAccent: {
      fontRole: "mono",
      size: 10.6,
      weight: 700,
      leading: 12.6,
      color: "accentBright",
      tnum: true,
    },
    tileValue: {
      fontRole: "mono",
      size: 10.4,
      weight: 700,
      leading: 12.2,
      color: "ink",
      tnum: true,
    },
    tileValueAccent: {
      fontRole: "mono",
      size: 11.4,
      weight: 700,
      leading: 13.0,
      color: "accentBright",
      tnum: true,
    },
    tileSub: {
      fontRole: "sans",
      size: 5.0,
      weight: 600,
      leading: 6.8,
      color: "accent",
      letterSpacing: 0.55,
    },
    noticeAr: {
      fontRole: "arabic",
      size: 6.4,
      weight: 400,
      leading: 9.4,
      color: "ink",
    },
    noticeEn: {
      fontRole: "sans",
      size: 5.2,
      weight: 500,
      leading: 7.2,
      color: "muted",
      letterSpacing: 0.3,
    },
    ticketMono: {
      fontRole: "mono",
      size: 5.4,
      weight: 500,
      leading: 7.4,
      color: "subtle",
      tnum: true,
    },
    stubIata: {
      fontRole: "sans",
      size: 13.5,
      weight: 700,
      leading: 15,
      color: "ink",
      letterSpacing: 0.4,
    },
    stubFlight: {
      fontRole: "mono",
      size: 7.8,
      weight: 700,
      leading: 9.5,
      color: "accentBright",
      tnum: true,
    },
    stubPaxEn: {
      fontRole: "sans",
      size: 6.8,
      weight: 700,
      leading: 8.8,
      color: "ink",
      letterSpacing: 0.25,
    },
    stubPaxAr: {
      fontRole: "arabic",
      size: 7.2,
      weight: 700,
      leading: 10.2,
      color: "accentBright",
    },
    stubSeat: {
      fontRole: "mono",
      size: 13.5,
      weight: 700,
      leading: 15,
      color: "accentBright",
      tnum: true,
    },
    stubVal: {
      fontRole: "mono",
      size: 8.6,
      weight: 700,
      leading: 10.6,
      color: "ink",
      tnum: true,
    },
    stubCaptionEn: {
      fontRole: "sans",
      size: 5.2,
      weight: 700,
      leading: 7.0,
      color: "accentBright",
      letterSpacing: 0.9,
    },
    stubCaptionAr: {
      fontRole: "arabic",
      size: 6.5,
      weight: 700,
      leading: 9.2,
      color: "ink",
    },
    stubMetaMono: {
      fontRole: "mono",
      size: 5.6,
      weight: 600,
      leading: 7.6,
      color: "muted",
      tnum: true,
    },
  },
});

// ── Theme 4: Priority Checked Baggage Tag ────────────────────────────────────
const bagTagTheme = theme({
  colors: {
    paper: "#FFFFFF",
    obsidian: "#0E1218",
    obsidianSoft: "#18202B",
    crimson: "#9F1D26",
    crimsonDark: "#701219",
    gold: "#D8B572",
    goldBright: "#F1DCB0",
    goldDim: "#8B7142",
    claimBg: "#F6F1E6",
    ink: "#11151B",
    muted: "#58626E",
    subtle: "#7F8996",
    border: "#D4DAE2",
    white: "#FFFFFF",
  },
  fonts: BILINGUAL_FONTS,
  textStyles: {
    foldEn: {
      fontRole: "sans",
      size: 5.1,
      weight: 700,
      leading: 6.8,
      color: "gold",
      letterSpacing: 1.0,
    },
    foldAr: {
      fontRole: "arabic",
      size: 6.0,
      weight: 400,
      leading: 8.4,
      color: "goldBright",
    },
    brandTagEn: {
      fontRole: "sans",
      size: 7.2,
      weight: 700,
      leading: 9.0,
      color: "white",
      letterSpacing: 1.4,
    },
    brandTagAr: {
      fontRole: "kufi",
      size: 8.6,
      weight: 700,
      leading: 11.4,
      color: "goldBright",
    },
    priorityEn: {
      fontRole: "sans",
      size: 10.5,
      weight: 700,
      leading: 12.2,
      color: "white",
      letterSpacing: 2.1,
    },
    priorityAr: {
      fontRole: "kufi",
      size: 10.6,
      weight: 700,
      leading: 13.8,
      color: "goldBright",
    },
    prioritySub: {
      fontRole: "sans",
      size: 5.0,
      weight: 600,
      leading: 6.8,
      color: "goldBright",
      letterSpacing: 0.9,
    },
    licensePlate: {
      fontRole: "mono",
      size: 9.4,
      weight: 700,
      leading: 11.2,
      color: "ink",
      letterSpacing: 1.3,
      tnum: true,
    },
    hubLabelEn: {
      fontRole: "sans",
      size: 5.2,
      weight: 600,
      leading: 7.0,
      color: "gold",
      letterSpacing: 1.1,
    },
    hubLabelAr: {
      fontRole: "arabic",
      size: 6.2,
      weight: 400,
      leading: 8.6,
      color: "goldBright",
    },
    hubCode: {
      fontRole: "sans",
      size: 46,
      weight: 700,
      leading: 45,
      color: "white",
      letterSpacing: 2.2,
    },
    hubCityEn: {
      fontRole: "sans",
      size: 7.2,
      weight: 700,
      leading: 9.2,
      color: "goldBright",
      letterSpacing: 1.1,
    },
    hubCityAr: {
      fontRole: "kufi",
      size: 8.4,
      weight: 700,
      leading: 11.5,
      color: "gold",
    },
    hubFlight: {
      fontRole: "mono",
      size: 7.2,
      weight: 700,
      leading: 9.0,
      color: "white",
      tnum: true,
    },
    cellLabelEn: {
      fontRole: "sans",
      size: 4.9,
      weight: 600,
      leading: 6.6,
      color: "subtle",
      letterSpacing: 0.7,
    },
    cellLabelAr: {
      fontRole: "arabic",
      size: 5.8,
      weight: 400,
      leading: 8.0,
      color: "muted",
    },
    cellVal: {
      fontRole: "sans",
      size: 7.8,
      weight: 700,
      leading: 9.6,
      color: "ink",
      letterSpacing: 0.2,
    },
    cellValMono: {
      fontRole: "mono",
      size: 8.2,
      weight: 700,
      leading: 10.0,
      color: "ink",
      tnum: true,
    },
    cellValAr: {
      fontRole: "arabic",
      size: 7.6,
      weight: 700,
      leading: 10.4,
      color: "ink",
    },
    tearNoteEn: {
      fontRole: "sans",
      size: 4.8,
      weight: 700,
      leading: 6.4,
      color: "muted",
      letterSpacing: 0.75,
    },
    tearNoteAr: {
      fontRole: "arabic",
      size: 5.6,
      weight: 700,
      leading: 7.8,
      color: "ink",
    },
    claimPlate: {
      fontRole: "mono",
      size: 7.4,
      weight: 700,
      leading: 9.0,
      color: "ink",
      letterSpacing: 1.0,
      tnum: true,
    },
    claimSmallEn: {
      fontRole: "sans",
      size: 5.0,
      weight: 600,
      leading: 6.8,
      color: "muted",
      letterSpacing: 0.4,
    },
    claimSmallAr: {
      fontRole: "arabic",
      size: 5.8,
      weight: 400,
      leading: 8.2,
      color: "ink",
    },
  },
});

// ── Reusable Bilingual Helpers ───────────────────────────────────────────────

function bilingualLabel(
  en: string,
  ar: string,
  enStyle = "labelEn",
  arStyle = "labelAr",
): NodeSpec {
  return row({ valign: "center", gap: 3 }, [text(enStyle, en), spring(1), text(arStyle, ar)]);
}

function compactBilingualLabel(
  en: string,
  ar: string,
  enStyle = "labelEn",
  arStyle = "labelAr",
): NodeSpec {
  return row({ valign: "center", gap: 4.5 }, [text(enStyle, en), text(arStyle, ar)]);
}

function metricTile(opts: {
  en: string;
  ar: string;
  value: string;
  sub?: string;
  highlight?: boolean;
}): NodeSpec {
  const { en, ar, value, sub, highlight = false } = opts;
  return box(
    {
      fill: highlight ? "accentSoft" : "surface",
      stroke: {
        weight: highlight ? 0.85 : 0.5,
        color: highlight ? "accent" : "rule",
      },
      radius: 3.5,
      padding: [4.5, 6.5, 4.5, 6.5],
      align: "stretch",
    },
    stack({ gap: 1.5, align: "stretch" }, [
      bilingualLabel(en, ar),
      row({ valign: "end", gap: 3 }, [
        text(highlight ? "tileValueAccent" : "tileValue", value),
        sub ? spring(1) : null,
        sub ? text("tileSub", sub) : null,
      ]),
    ]),
  );
}

// ── Boarding Pass Spec & Shared Layout Builder ───────────────────────────────

interface BoardingPassData {
  id: string;
  bookmark: string;
  themeName: "obsidianFirst" | "alabasterVoyager";
  stubThemeName?: "emeraldStub";
  topRibbon: FillInput;
  cabinRibbon: FillInput;
  markKey: string;
  latticeKey: string;
  routePlaneKey: string;
  miniPlaneKey: string;
  pdf417Key: string;
  qrKey: string;
  notchTopKey: string;
  notchBottomKey: string;
  cabinEn: string;
  cabinAr: string;
  cabinShortEn: string;
  cabinShortAr: string;
  cabinCode: string;
  originCode: string;
  originCityEn: string;
  originCityAr: string;
  destCode: string;
  destCityEn: string;
  destCityAr: string;
  duration: string;
  aircraft: string;
  passengerEn: string;
  passengerShortEn: string;
  passengerAr: string;
  flight: string;
  date: string;
  dateShort: string;
  boarding: string;
  depart: string;
  gate: string;
  seat: string;
  seatNote: string;
  group: string;
  seq: string;
  pnr: string;
  eticketLine: string;
}

function buildBoardingPassPage(d: BoardingPassData) {
  const headerMain = layer([
    layerItem(
      { align: "stretch", valign: "stretch" },
      image(d.latticeKey, {
        fit: "cover",
        width: MAIN_COUPON_WIDTH,
        height: 40,
        align: "stretch",
        valign: "stretch",
      }),
    ),
    layerItem(
      { align: "stretch", valign: "center", inset: [5, 16, 5, 16] },
      row({ valign: "center", gap: 8 }, [
        image(d.markKey, {
          width: 26,
          height: 26,
          align: "stretch",
          valign: "stretch",
        }),
        stack({ gap: 1 }, [
          text("brandEn", "AL-MADA AIRWAYS"),
          text("brandSubEn", `BOARDING PASS · ${d.cabinEn}`),
        ]),
        spring(1),
        stack({ align: "end", gap: 0 }, [
          text("brandAr", "خطوط المدى"),
          text("brandSubAr", `بطاقة الصعود · ${d.cabinAr}`),
        ]),
      ]),
    ),
  ]);

  const mainCoupon = box(
    { width: MAIN_COUPON_WIDTH, align: "stretch", valign: "stretch" },
    stack({ align: "stretch" }, [
      // Top header band
      box(
        {
          height: 40,
          fill: "headerBg",
          align: "stretch",
          valign: "stretch",
        },
        headerMain,
      ),
      hRule({ weight: 0.6, color: "rule" }),
      // Main coupon body
      flex(
        1,
        box(
          {
            padding: [7.5, 16, 7.5, 16],
            align: "stretch",
            valign: "stretch",
          },
          stack({ gap: 0, align: "stretch" }, [
            // Zone A: Route hero (Origin left | Flight Track center | Destination right)
            row({ valign: "center", gap: 6 }, [
              box(
                { width: 120, align: "stretch" },
                stack({ gap: 1, align: "stretch" }, [
                  text("iataCode", d.originCode),
                  text("cityEn", d.originCityEn),
                  // RTL align: "end" aligns Arabic flush-left under origin code
                  text("cityAr", d.originCityAr, { align: "end" }),
                ]),
              ),
              flex(
                1,
                stack({ align: "center", gap: 1.5 }, [
                  text("duration", `${d.duration} · رحلة مباشرة`, {
                    align: "center",
                  }),
                  image(d.routePlaneKey, {
                    width: 122,
                    height: 21,
                    align: "stretch",
                    valign: "stretch",
                  }),
                  text("aircraftMeta", d.aircraft, { align: "center" }),
                ]),
              ),
              box(
                { width: 120, align: "stretch" },
                stack({ gap: 1, align: "stretch" }, [
                  text("iataCode", d.destCode, { align: "end" }),
                  text("cityEn", d.destCityEn, { align: "end" }),
                  // RTL align: "start" aligns Arabic flush-right under destination code
                  text("cityAr", d.destCityAr, { align: "start" }),
                ]),
              ),
            ]),

            box(
              { padding: [4.5, 0, 4.5, 0], align: "stretch" },
              hRule({ weight: 0.5, color: "rule" }),
            ),

            // Zone B: Passenger + primary flight info row
            grid(
              {
                columns: [fr(2.25), fr(0.95), fr(0.95), fr(0.85)],
                colGap: 10,
                align: "stretch",
              },
              [
                stack({ gap: 1, align: "stretch" }, [
                  compactBilingualLabel("PASSENGER", "الراكب"),
                  text("passengerEn", d.passengerEn),
                  text("passengerAr", d.passengerAr, { align: "end" }),
                ]),
                stack({ gap: 1.5, align: "stretch" }, [
                  compactBilingualLabel("FLIGHT", "الرحلة"),
                  text("monoAccent", d.flight),
                ]),
                stack({ gap: 1.5, align: "stretch" }, [
                  compactBilingualLabel("DATE", "التاريخ"),
                  text("monoValue", d.date),
                ]),
                stack({ gap: 1.5, align: "stretch" }, [
                  compactBilingualLabel("BOARDING", "الصعود"),
                  text("monoAccent", d.boarding),
                ]),
              ],
            ),

            box({ height: 5.5 }),

            // Zone C: 5-tile flight operational strip (Gate, Seat, Depart, Group, Seq/PNR)
            grid(
              {
                columns: [fr(1.0), fr(1.15), fr(0.95), fr(0.95), fr(1.05)],
                colGap: 6,
                align: "stretch",
              },
              [
                metricTile({
                  en: "GATE",
                  ar: "البوابة",
                  value: d.gate,
                  highlight: true,
                }),
                metricTile({
                  en: "SEAT",
                  ar: "المقعد",
                  value: d.seat,
                  sub: d.seatNote,
                  highlight: true,
                }),
                metricTile({
                  en: "DEPART",
                  ar: "الإقلاع",
                  value: d.depart,
                }),
                metricTile({
                  en: "GROUP",
                  ar: "المجموعة",
                  value: d.group,
                }),
                metricTile({
                  en: "SEQ / PNR",
                  ar: "الحجز",
                  value: d.pnr,
                  sub: `#${d.seq}`,
                }),
              ],
            ),

            spring(1),

            // Zone D: Real PDF417 IATA BCBP barcode + bilingual boarding instructions
            row({ gap: 10, valign: "center" }, [
              box(
                {
                  width: 162,
                  fill: "barcodePaper",
                  stroke: { weight: 0.5, color: "rule" },
                  radius: 3,
                  padding: [4, 6, 4, 6],
                  align: "center",
                  valign: "center",
                },
                image(d.pdf417Key, {
                  width: 148,
                  height: 28.8,
                  align: "stretch",
                  valign: "stretch",
                }),
              ),
              flex(
                1,
                stack({ gap: 2, align: "stretch" }, [
                  text(
                    "noticeAr",
                    "تُغلق بوابة الصعود قبل ٢٠ دقيقة من الإقلاع · يُرجى إبراز جواز السفر",
                    { align: "start" },
                  ),
                  text("noticeEn", "GATE CLOSES 20 MIN PRIOR TO DEPARTURE · PRESENT PASSPORT", {
                    align: "end",
                  }),
                  text("ticketMono", d.eticketLine, { align: "end" }),
                ]),
              ),
            ]),
          ]),
        ),
      ),
    ]),
  );

  // Right Gate Tear-Off Stub (159.75pt wide; optionally switches lexical theme!)
  const stubContent = stack({ align: "stretch" }, [
    // Stub header matching main coupon 40pt height
    box(
      {
        height: 40,
        fill: "headerBg",
        padding: [8, 11, 8, 11],
        align: "stretch",
        valign: "center",
      },
      box(
        {
          fill: d.cabinRibbon,
          radius: 3,
          padding: [4, 7, 4, 7],
          align: "stretch",
        },
        row({ valign: "center", gap: 4 }, [
          text("cabinBadgeEn", d.cabinShortEn),
          spring(1),
          text("cabinBadgeAr", d.cabinShortAr),
        ]),
      ),
    ),
    hRule({ weight: 0.6, color: "rule" }),
    flex(
      1,
      box(
        {
          padding: [9, 11, 8, 11],
          align: "stretch",
          valign: "stretch",
        },
        stack({ gap: 0, align: "stretch" }, [
          // Compact route + flight
          row({ valign: "center", gap: 4 }, [
            text("stubIata", d.originCode),
            image(d.miniPlaneKey, {
              width: 11,
              height: 11,
              align: "stretch",
              valign: "stretch",
            }),
            text("stubIata", d.destCode),
            spring(1),
            text("stubFlight", d.flight),
          ]),

          box({ height: 5 }),

          // Bilingual passenger name on stub
          stack({ gap: 0.5, align: "stretch" }, [
            text("stubPaxEn", d.passengerShortEn),
            text("stubPaxAr", d.passengerAr, { align: "start" }),
          ]),

          box({ padding: [5, 0, 5, 0], align: "stretch" }, hRule({ weight: 0.5, color: "rule" })),

          // 2x2 stub operational details
          grid(
            {
              columns: [fr(1), fr(1)],
              colGap: 8,
              rowGap: 5,
              align: "stretch",
            },
            [
              stack({ gap: 1, align: "stretch" }, [
                compactBilingualLabel("SEAT", "المقعد"),
                text("stubSeat", d.seat),
              ]),
              stack({ gap: 1, align: "stretch" }, [
                compactBilingualLabel("GATE", "البوابة"),
                text("stubSeat", d.gate),
              ]),
              stack({ gap: 1, align: "stretch" }, [
                compactBilingualLabel("BOARD", "الصعود"),
                text("stubVal", d.boarding),
              ]),
              stack({ gap: 1, align: "stretch" }, [
                compactBilingualLabel("DATE", "التاريخ"),
                text("stubVal", d.dateShort),
              ]),
            ],
          ),

          spring(1),

          // Real QR IATA BCBP badge + gate stub metadata
          row({ gap: 7, valign: "center" }, [
            box(
              {
                width: 44,
                height: 44,
                fill: "barcodePaper",
                stroke: { weight: 0.5, color: "rule" },
                radius: 3,
                padding: 3.5,
                align: "center",
                valign: "center",
              },
              image(d.qrKey, {
                width: 36,
                height: 36,
                align: "stretch",
                valign: "stretch",
              }),
            ),
            flex(
              1,
              stack({ gap: 1.5, align: "stretch" }, [
                text("stubCaptionEn", "GATE STUB"),
                text("stubCaptionAr", "قسيمة البوابة", { align: "end" }),
                text("stubMetaMono", `PNR ${d.pnr}`),
                text("stubMetaMono", `CLS ${d.cabinCode} · #${d.seq}`),
              ]),
            ),
          ]),
        ]),
      ),
    ),
  ]);

  const rightStub = box(
    {
      ...(d.stubThemeName ? { theme: d.stubThemeName } : {}),
      fill: "canvas",
      align: "stretch",
      valign: "stretch",
    },
    stubContent,
  );

  return page(
    {
      id: d.id,
      size: ATB2_SIZE,
      theme: d.themeName,
      fill: "canvas",
      bookmark: d.bookmark,
    },
    layer([
      // Base full-bleed boarding pass layout
      layerItem(
        { align: "stretch", valign: "stretch" },
        stack({ align: "stretch" }, [
          // Top metallic / brand gradient ribbon
          box({ height: 3.5, fill: d.topRibbon }),
          flex(
            1,
            row({ valign: "stretch" }, [
              mainCoupon,
              vRule({
                weight: PERF_WEIGHT,
                color: "perfRule",
                style: "dashed",
              }),
              flex(1, rightStub),
            ]),
          ),
        ]),
      ),
      // Top semicircular die-cut perforation punch notch
      layerItem(
        { align: "start", valign: "start", inset: { left: NOTCH_LEFT } },
        image(d.notchTopKey, {
          width: 16,
          height: 8,
          align: "stretch",
          valign: "stretch",
        }),
      ),
      // Bottom semicircular die-cut perforation punch notch
      layerItem(
        { align: "start", valign: "end", inset: { left: NOTCH_LEFT } },
        image(d.notchBottomKey, {
          width: 16,
          height: 8,
          align: "stretch",
          valign: "stretch",
        }),
      ),
    ]),
  );
}

// ── Page 3: Priority Checked Baggage Tag (2.5" x 7.0" = 180 x 504pt) ─────────

function buildBaggageTagPage() {
  const goldRibbon = linearGradient({
    start: { x: 0, y: 0 },
    end: { x: 1, y: 0 },
    stops: [
      { offset: 0, color: "#B8904D" },
      { offset: 0.5, color: "#F1DCB0" },
      { offset: 1, color: "#B8904D" },
    ],
  });

  const priorityGradient = linearGradient({
    start: { x: 0, y: 0 },
    end: { x: 1, y: 1 },
    stops: [
      { offset: 0, color: "crimson" },
      { offset: 1, color: "crimsonDark" },
    ],
  });

  return page(
    {
      id: "bag-tag-first",
      size: BAG_TAG_SIZE,
      theme: "bagTag",
      fill: "paper",
      bookmark: "Priority Baggage Tag — HND (MD 018)",
    },
    stack({ align: "stretch" }, [
      // Top metallic gold edge
      box({ height: 3, fill: goldRibbon }),

      // Handle-loop fold zone with mashrabiya lattice
      box(
        { height: 54, fill: "obsidian", align: "stretch", valign: "stretch" },
        layer([
          layerItem(
            { align: "stretch", valign: "stretch" },
            image("mashrabiyaBagTag", {
              width: 180,
              height: 54,
              fit: "cover",
              align: "stretch",
              valign: "stretch",
            }),
          ),
          layerItem(
            { align: "stretch", valign: "center", inset: [5, 10, 5, 10] },
            stack({ align: "center", gap: 4 }, [
              row({ valign: "center", gap: 6 }, [
                image("almadaMarkIvory", {
                  width: 20,
                  height: 20,
                  align: "stretch",
                  valign: "stretch",
                }),
                stack({ gap: 0 }, [
                  text("brandTagEn", "AL-MADA AIRWAYS"),
                  text("brandTagAr", "خطوط المدى", { align: "end" }),
                ]),
              ]),
              row({ valign: "center", gap: 4 }, [
                image("foldChevron", {
                  width: 6,
                  height: 4.3,
                  align: "stretch",
                  valign: "stretch",
                }),
                text("foldEn", "FOLD OVER HANDLE"),
                text("foldAr", "·"),
                text("foldAr", "اطوِ حول المقبض"),
                image("foldChevron", {
                  width: 6,
                  height: 4.3,
                  align: "stretch",
                  valign: "stretch",
                }),
              ]),
            ]),
          ),
        ]),
      ),

      hRule({ weight: 0.75, color: "goldDim", style: "dashed" }),

      // Crimson & Gold PRIORITY Band
      box(
        {
          fill: priorityGradient,
          padding: [6, 10, 6, 10],
          align: "stretch",
        },
        stack({ align: "stretch", gap: 1.5 }, [
          row({ valign: "center", gap: 4 }, [
            text("priorityEn", "PRIORITY"),
            spring(1),
            text("priorityAr", "أولوية"),
          ]),
          row({ valign: "center", justify: "center", gap: 4 }, [
            text("prioritySub", "FIRST CLASS BAGGAGE"),
            text("foldAr", "·"),
            text("foldAr", "أمتعة الدرجة الأولى"),
          ]),
        ]),
      ),

      // Primary Horizontal IATA Code 128C Barcode Zone
      box(
        {
          fill: "paper",
          padding: [9, 12, 7, 12],
          align: "center",
        },
        stack({ align: "center", gap: 4 }, [
          image("bagtagCode128H", {
            width: 146,
            height: 44,
            align: "stretch",
            valign: "stretch",
          }),
          text("licensePlate", "0 618 492018", { align: "center" }),
        ]),
      ),

      // Giant Obsidian Destination Hub Block (HND)
      box(
        {
          padding: [0, 9, 0, 9],
          align: "stretch",
        },
        box(
          {
            fill: "obsidian",
            stroke: { weight: 1.0, color: "gold" },
            radius: 4.5,
            padding: [8.5, 10, 7.5, 10],
            align: "stretch",
          },
          stack({ gap: 2.5, align: "stretch" }, [
            bilingualLabel("FINAL DESTINATION", "الوجهة النهائية", "hubLabelEn", "hubLabelAr"),
            text("hubCode", "HND", { align: "center" }),
            row({ valign: "center", gap: 4 }, [
              text("hubCityEn", "TOKYO HANEDA"),
              spring(1),
              text("hubCityAr", "طوكيو هانيدا"),
            ]),
            box(
              { padding: [2, 0, 2, 0], align: "stretch" },
              hRule({ weight: 0.5, color: "goldDim" }),
            ),
            row({ valign: "center" }, [
              text("hubFlight", "MD 018"),
              spring(1),
              text("hubFlight", "08 DEC 26"),
              spring(1),
              text("hubFlight", "24 KG"),
            ]),
          ]),
        ),
      ),

      // Middle Section: Side-Read Vertical Conveyor Code 128C + Routing Details
      flex(
        1,
        box(
          {
            padding: [9, 10, 8, 10],
            align: "stretch",
            valign: "stretch",
          },
          row({ gap: 8, valign: "stretch" }, [
            box(
              {
                width: 40,
                fill: "paper",
                stroke: { weight: 0.5, color: "border" },
                radius: 3,
                padding: [5, 4, 5, 4],
                align: "center",
                valign: "center",
              },
              image("bagtagCode128V", {
                width: 30,
                height: 104,
                align: "stretch",
                valign: "stretch",
              }),
            ),
            flex(
              1,
              stack({ gap: 5, align: "stretch" }, [
                stack({ gap: 0.5, align: "stretch" }, [
                  bilingualLabel("FROM", "من", "cellLabelEn", "cellLabelAr"),
                  row({ valign: "center" }, [
                    text("cellValMono", "DXB / T3"),
                    spring(1),
                    text("cellValAr", "دبي"),
                  ]),
                ]),
                hRule({ weight: 0.45, color: "border" }),
                stack({ gap: 0.5, align: "stretch" }, [
                  bilingualLabel("PASSENGER", "الراكب", "cellLabelEn", "cellLabelAr"),
                  text("cellVal", "AL-MANSOURI / TARIQ"),
                  text("cellValAr", "طارق المنصوري", { align: "start" }),
                ]),
                hRule({ weight: 0.45, color: "border" }),
                grid({ columns: [fr(1), fr(1)], colGap: 6, align: "stretch" }, [
                  stack({ gap: 0.5, align: "stretch" }, [
                    compactBilingualLabel("PNR", "الحجز", "cellLabelEn", "cellLabelAr"),
                    text("cellValMono", "K7M9QX"),
                  ]),
                  stack({ gap: 0.5, align: "stretch" }, [
                    compactBilingualLabel("SEAT", "المقعد", "cellLabelEn", "cellLabelAr"),
                    text("cellValMono", "1A / F"),
                  ]),
                ]),
                hRule({ weight: 0.45, color: "border" }),
                grid({ columns: [fr(1), fr(1)], colGap: 6, align: "stretch" }, [
                  stack({ gap: 0.5, align: "stretch" }, [
                    compactBilingualLabel("PIECES", "القطع", "cellLabelEn", "cellLabelAr"),
                    text("cellValMono", "1 OF 2"),
                  ]),
                  stack({ gap: 0.5, align: "stretch" }, [
                    compactBilingualLabel("SEQ", "التسلسل", "cellLabelEn", "cellLabelAr"),
                    text("cellValMono", "#001"),
                  ]),
                ]),
              ]),
            ),
          ]),
        ),
      ),

      // Perforation Seam for Passenger Claim Stub
      hRule({ weight: 0.75, color: "muted", style: "dashed" }),

      // Bottom Tear-Off Passenger Claim Receipt Sticker
      box(
        {
          fill: "claimBg",
          padding: [7, 10, 8, 10],
          align: "stretch",
        },
        stack({ gap: 4, align: "stretch" }, [
          row({ valign: "center", gap: 4 }, [
            text("tearNoteEn", "CLAIM RECEIPT"),
            spring(1),
            text("tearNoteAr", "إيصال استلام الأمتعة"),
          ]),
          box(
            {
              fill: "paper",
              stroke: { weight: 0.45, color: "border" },
              radius: 2.5,
              padding: [3.5, 6, 3.5, 6],
              align: "center",
            },
            stack({ align: "center", gap: 2 }, [
              image("bagtagCode128H", {
                width: 122,
                height: 22,
                align: "stretch",
                valign: "stretch",
              }),
              text("claimPlate", "0 618 492018", { align: "center" }),
            ]),
          ),
          row({ valign: "center", gap: 4 }, [
            text("claimSmallEn", [span({ weight: 700, color: "ink" }, "DXB → HND"), " · MD 018"]),
            spring(1),
            text("claimSmallAr", "احتفظ به للاستلام"),
          ]),
        ]),
      ),

      box({ height: 2.5, fill: goldRibbon }),
    ]),
  );
}

// ── Assemble Multi-Format Bilingual Travel Pack ──────────────────────────────

const goldRibbonGradient = linearGradient({
  start: { x: 0, y: 0 },
  end: { x: 1, y: 0 },
  stops: [
    { offset: 0, color: "#9C793D" },
    { offset: 0.38, color: "#F1DCB0" },
    { offset: 0.72, color: "#D8B572" },
    { offset: 1, color: "#9C793D" },
  ],
});

const emeraldRibbonGradient = linearGradient({
  start: { x: 0, y: 0 },
  end: { x: 1, y: 0 },
  stops: [
    { offset: 0, color: "#0A3A2F" },
    { offset: 0.65, color: "#156350" },
    { offset: 1, color: "#B9853A" },
  ],
});

const spec = document({
  metadata: {
    title: "Al-Mada Airways (خطوط المدى) — Bilingual Boarding Passes & Priority Baggage Tag",
    author: "Al-Mada Airways",
    subject: "Bilingual Arabic RTL + English ATB2 Boarding Passes and Checked Baggage Tag",
    keywords: ["boarding-pass", "arabic", "rtl", "bilingual", "bcbp", "pdf417", "code128", "f10"],
  },
  defaultPageSize: ATB2_SIZE,
  defaultTheme: "obsidianFirst",
  themes: {
    obsidianFirst,
    alabasterVoyager,
    emeraldStub,
    bagTag: bagTagTheme,
  },
  pages: [
    buildBoardingPassPage({
      id: "first-class-dxb-hnd",
      bookmark: "First Class Boarding Pass — DXB → HND (MD 018)",
      themeName: "obsidianFirst",
      topRibbon: goldRibbonGradient,
      cabinRibbon: goldRibbonGradient,
      markKey: "almadaMarkGold",
      latticeKey: "mashrabiyaGold",
      routePlaneKey: "routePlaneGold",
      miniPlaneKey: "planeMiniGold",
      pdf417Key: "bcbpFirstPdf417",
      qrKey: "qrFirstStub",
      notchTopKey: "notchTopObsidian",
      notchBottomKey: "notchBottomObsidian",
      cabinEn: "FIRST CLASS",
      cabinAr: "الدرجة الأولى",
      cabinShortEn: "FIRST",
      cabinShortAr: "الأولى",
      cabinCode: "F",
      originCode: "DXB",
      originCityEn: "DUBAI INTL · TERMINAL 3",
      originCityAr: "دبي الدولي — مبنى ٣",
      destCode: "HND",
      destCityEn: "TOKYO HANEDA · TERMINAL 3",
      destCityAr: "طوكيو هانيدا — مبنى ٣",
      duration: "09H 05M",
      aircraft: "NON-STOP · BOEING 787-9",
      passengerEn: "AL-MANSOURI / TARIQ MR",
      passengerShortEn: "AL-MANSOURI / TARIQ",
      passengerAr: "طارق المنصوري",
      flight: "MD 018",
      date: "08 DEC 26",
      dateShort: "08 DEC",
      boarding: "23:15",
      depart: "00:20",
      gate: "A14",
      seat: "1A",
      seatNote: "SUITE",
      group: "FIRST",
      seq: "001",
      pnr: "K7M9QX",
      eticketLine: "ETKT 618-2490184720 · AL-MADA ROYALE 804912330",
    }),
    buildBoardingPassPage({
      id: "voyager-lhr-dxb",
      bookmark: "Voyager Boarding Pass — LHR → DXB (MD 104)",
      themeName: "alabasterVoyager",
      stubThemeName: "emeraldStub",
      topRibbon: emeraldRibbonGradient,
      cabinRibbon: goldRibbonGradient,
      markKey: "almadaMarkEmerald",
      latticeKey: "mashrabiyaEmerald",
      routePlaneKey: "routePlaneEmerald",
      miniPlaneKey: "planeMiniGold",
      pdf417Key: "bcbpVoyagerPdf417",
      qrKey: "qrVoyagerStub",
      notchTopKey: "notchTopVoyager",
      notchBottomKey: "notchBottomVoyager",
      cabinEn: "VOYAGER ECONOMY",
      cabinAr: "الدرجة السياحية",
      cabinShortEn: "VOYAGER",
      cabinShortAr: "السياحية",
      cabinCode: "Y",
      originCode: "LHR",
      originCityEn: "LONDON HEATHROW · T4",
      originCityAr: "لندن هيثرو — مبنى ٤",
      destCode: "DXB",
      destCityEn: "DUBAI INTL · TERMINAL 3",
      destCityAr: "دبي الدولي — مبنى ٣",
      duration: "06H 55M",
      aircraft: "NON-STOP · AIRBUS A350-900",
      passengerEn: "HADDAD / LAYLA MS",
      passengerShortEn: "HADDAD / LAYLA",
      passengerAr: "ليلى حداد",
      flight: "MD 104",
      date: "08 DEC 26",
      dateShort: "08 DEC",
      boarding: "13:20",
      depart: "14:05",
      gate: "B36",
      seat: "24K",
      seatNote: "WINDOW",
      group: "ZONE 3",
      seq: "142",
      pnr: "R4N8VP",
      eticketLine: "ETKT 618-2490883104 · AL-MADA HORIZON 510294811",
    }),
    buildBaggageTagPage(),
  ],
});

const doc: BuiltDocument = builtDocument({
  spec,
  assets: {
    almadaMarkGold: assetFile("assets/almada-mark-gold.svg"),
    almadaMarkEmerald: assetFile("assets/almada-mark-emerald.svg"),
    almadaMarkIvory: assetFile("assets/almada-mark-ivory.svg"),
    mashrabiyaGold: assetFile("assets/mashrabiya-gold.svg"),
    mashrabiyaEmerald: assetFile("assets/mashrabiya-emerald.svg"),
    mashrabiyaBagTag: assetFile("assets/mashrabiya-bagtag.svg"),
    routePlaneGold: assetFile("assets/route-plane-gold.svg"),
    routePlaneEmerald: assetFile("assets/route-plane-emerald.svg"),
    planeMiniGold: assetFile("assets/plane-mini-gold.svg"),
    bcbpFirstPdf417: assetFile("assets/bcbp-first-pdf417.svg"),
    bcbpVoyagerPdf417: assetFile("assets/bcbp-voyager-pdf417.svg"),
    qrFirstStub: assetFile("assets/qr-first-stub.svg"),
    qrVoyagerStub: assetFile("assets/qr-voyager-stub.svg"),
    notchTopObsidian: assetFile("assets/notch-top-obsidian.svg"),
    notchBottomObsidian: assetFile("assets/notch-bottom-obsidian.svg"),
    notchTopVoyager: assetFile("assets/notch-top-voyager.svg"),
    notchBottomVoyager: assetFile("assets/notch-bottom-voyager.svg"),
    bagtagCode128H: assetFile("assets/bagtag-code128-h.svg"),
    bagtagCode128V: assetFile("assets/bagtag-code128-v.svg"),
    foldChevron: assetFile("assets/fold-chevron.svg"),
  },
  fonts: [fontDir("fonts")],
});

export default doc;
