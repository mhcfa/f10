export { CONSULTING_COLOR_TOKENS, CONSULTING_FORMATS, resolveFormatProfile } from "./tokens.js";

export type {
  BulletMarkerKind,
  ConsultingColorToken,
  ConsultingFormat,
  ConsultingFormatProfile,
  ConsultingGapsProfile,
  ConsultingInsetsProfile,
  ConsultingListMarkerProfile,
  ConsultingMaxWidthsProfile,
  ConsultingThemeKey,
  GridDividers,
  GridFlow,
  GridSpanInput,
  HeroAlign,
  HeroMetaLayout,
  HeroRule,
  HeroTitleScale,
  HeroValign,
  PageNumberDisplay,
  SemanticTone,
  TakeawayTone,
  TitleBandMode,
} from "./tokens.js";

export {
  CONSULTING_DARK_16X9,
  CONSULTING_DARK_4X5,
  CONSULTING_DARK_COLORS,
  CONSULTING_LIGHT_16X9,
  CONSULTING_LIGHT_4X5,
  CONSULTING_LIGHT_COLORS,
  consultingThemes,
} from "./themes.js";

export { applyFinancialInlines, applyFinancialTextRules, upper } from "./text.js";

export {
  branding,
  consultingDocument,
  consultingPage,
  disclaimer,
  footer,
  source,
  sticker,
  tracker,
} from "./chrome.js";

export type {
  BottomChrome,
  BrandingChrome,
  BrandingOptions,
  ConsultingDocumentOptions,
  ConsultingPageOptions,
  DisclaimerChrome,
  FooterChrome,
  FooterOptions,
  SourceOptions,
  SourceSpec,
  StickerChrome,
  TopChromeOptions,
  TopLeftChrome,
  TrackerChrome,
} from "./chrome.js";

export { module, slideGrid } from "./grid.js";

export type { GridModule, HairlineOptions, ModuleOptions, SlideGridOptions } from "./grid.js";

export { hero } from "./hero.js";

export type { HeroBylineInput, HeroMetaItemInput, HeroOptions } from "./hero.js";

export { toc } from "./toc.js";

export type { TocColumnsOptions, TocEntryInput, TocOptions } from "./toc.js";

export { bullets, exhibitFrame, kpi, p, takeaway } from "./atoms.js";

export type {
  BulletItemInput,
  BulletLeadItemInput,
  BulletRunsItemInput,
  BulletsOptions,
  ExhibitFrameOptions,
  KpiOptions,
  ParagraphOptions,
  TakeawayOptions,
} from "./atoms.js";
