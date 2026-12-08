import type {
  DocumentSpec,
  FlexChildInput,
  InlinesInput,
  Maybe,
  NodeSpec,
  PageSpec,
  ThemeSpec,
} from "f10-engine";

import {
  bullets as bulletsImpl,
  exhibitFrame as exhibitFrameImpl,
  kpi as kpiImpl,
  p as pImpl,
  takeaway as takeawayImpl,
} from "./atoms.js";
import type {
  BulletItemInput,
  BulletsOptions,
  ExhibitFrameOptions,
  KpiOptions,
  ParagraphOptions,
  TakeawayOptions,
} from "./atoms.js";
import {
  branding as brandingImpl,
  consultingDocument as consultingDocumentImpl,
  consultingPage as consultingPageImpl,
  disclaimer as disclaimerImpl,
  footer as footerImpl,
  source as sourceImpl,
  sticker as stickerImpl,
  tracker as trackerImpl,
} from "./chrome.js";
import type {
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
  TrackerChrome,
} from "./chrome.js";
import { module as moduleImpl, slideGrid as slideGridImpl } from "./grid.js";
import type { GridModule, ModuleOptions, SlideGridOptions } from "./grid.js";
import { hero as heroImpl } from "./hero.js";
import type { HeroOptions } from "./hero.js";
import { consultingThemes } from "./themes.js";
import { toc as tocImpl } from "./toc.js";
import type { TocEntryInput, TocOptions } from "./toc.js";
import type { ConsultingFormat, ConsultingFormatProfile } from "./tokens.js";
import { resolveFormatProfile } from "./tokens.js";

export {
  CONSULTING_COLOR_TOKENS,
  CONSULTING_FORMATS,
  CONSULTING_TABLE_STYLES,
  CONSULTING_TEXT_STYLES,
  resolveFormatProfile,
} from "./tokens.js";

export type {
  BulletMarkerKind,
  ConsultingColorToken,
  ConsultingFormat,
  ConsultingFormatProfile,
  ConsultingGapsProfile,
  ConsultingInsetsProfile,
  ConsultingListMarkerProfile,
  ConsultingMaxWidthsProfile,
  ConsultingTableStyle,
  ConsultingTextStyle,
  ConsultingThemeKey,
  GridDividers,
  GridFlow,
  GridSpanInput,
  HeroAlign,
  HeroMetaLayout,
  HeroRule,
  HeroTitleScale,
  HeroValign,
  KpiDeltaLayout,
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
  TopRightChrome,
  TrackerChrome,
} from "./chrome.js";

export type { GridModule, HairlineOptions, ModuleOptions, SlideGridOptions } from "./grid.js";

export type { HeroBylineInput, HeroMetaItemInput, HeroOptions } from "./hero.js";

export type { TocColumnsOptions, TocEntryInput, TocOptions } from "./toc.js";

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

export interface ConsultingKit {
  readonly format: ConsultingFormat;
  readonly profile: ConsultingFormatProfile;
  readonly themes: { readonly light: ThemeSpec; readonly dark: ThemeSpec };
  readonly document: (options: ConsultingDocumentOptions) => DocumentSpec;
  readonly page: (options?: ConsultingPageOptions, body?: Maybe<NodeSpec>) => PageSpec;
  readonly branding: {
    (title: string, subtitle?: string): BrandingChrome;
    (options: BrandingOptions): BrandingChrome;
  };
  readonly tracker: (label: string) => TrackerChrome;
  readonly sticker: (runs: InlinesInput) => StickerChrome;
  readonly source: {
    (cite: InlinesInput): SourceSpec;
    (options: SourceOptions): SourceSpec;
  };
  readonly footer: (options: FooterOptions) => FooterChrome;
  readonly disclaimer: (runs: InlinesInput) => DisclaimerChrome;
  readonly slideGrid: {
    (modules: readonly Maybe<GridModule>[]): NodeSpec;
    (options: SlideGridOptions, modules: readonly Maybe<GridModule>[]): NodeSpec;
  };
  readonly module: (
    options: ModuleOptions,
    body?: Maybe<FlexChildInput> | readonly Maybe<FlexChildInput>[],
  ) => GridModule;
  readonly hero: (options: HeroOptions) => NodeSpec;
  readonly toc: {
    (entries: readonly Maybe<TocEntryInput>[]): NodeSpec;
    (options: TocOptions, entries: readonly Maybe<TocEntryInput>[]): NodeSpec;
  };
  readonly exhibitFrame: (options: ExhibitFrameOptions) => NodeSpec;
  readonly p: (runs: InlinesInput, options?: ParagraphOptions) => NodeSpec;
  readonly bullets: (
    items: readonly Maybe<BulletItemInput>[],
    options?: BulletsOptions,
  ) => NodeSpec;
  readonly kpi: (options: KpiOptions) => NodeSpec;
  readonly takeaway: (runs: InlinesInput, options?: TakeawayOptions) => NodeSpec;
}

function buildConsultingKit(format: ConsultingFormat): ConsultingKit {
  const profile = resolveFormatProfile(format);
  const themes = consultingThemes(format);

  function slideGrid(modules: readonly Maybe<GridModule>[]): NodeSpec;
  function slideGrid(options: SlideGridOptions, modules: readonly Maybe<GridModule>[]): NodeSpec;
  function slideGrid(
    optionsOrModules: SlideGridOptions | readonly Maybe<GridModule>[],
    maybeModules?: readonly Maybe<GridModule>[],
  ): NodeSpec {
    return slideGridImpl(profile, optionsOrModules, maybeModules);
  }

  function toc(entries: readonly Maybe<TocEntryInput>[]): NodeSpec;
  function toc(options: TocOptions, entries: readonly Maybe<TocEntryInput>[]): NodeSpec;
  function toc(
    optionsOrEntries: TocOptions | readonly Maybe<TocEntryInput>[],
    maybeEntries?: readonly Maybe<TocEntryInput>[],
  ): NodeSpec {
    return tocImpl(profile, optionsOrEntries, maybeEntries);
  }

  return Object.freeze({
    format,
    profile,
    themes,
    document: (options: ConsultingDocumentOptions): DocumentSpec =>
      consultingDocumentImpl(profile, options),
    page: (options?: ConsultingPageOptions, body?: Maybe<NodeSpec>): PageSpec =>
      consultingPageImpl(profile, options, body),
    branding: brandingImpl,
    tracker: trackerImpl,
    sticker: stickerImpl,
    source: sourceImpl,
    footer: footerImpl,
    disclaimer: disclaimerImpl,
    slideGrid,
    module: moduleImpl,
    hero: (options: HeroOptions): NodeSpec => heroImpl(profile, options),
    toc,
    exhibitFrame: (options: ExhibitFrameOptions): NodeSpec => exhibitFrameImpl(profile, options),
    p: pImpl,
    bullets: (items: readonly Maybe<BulletItemInput>[], options?: BulletsOptions): NodeSpec =>
      bulletsImpl(profile, items, options),
    kpi: (options: KpiOptions): NodeSpec => kpiImpl(profile, options),
    takeaway: (runs: InlinesInput, options?: TakeawayOptions): NodeSpec =>
      takeawayImpl(profile, runs, options),
  });
}

const KIT_16X9: ConsultingKit = buildConsultingKit("16:9");
const KIT_4X5: ConsultingKit = buildConsultingKit("4:5");

/**
 * Returns the cached, frozen `ConsultingKit` bound to `format` (defaults to `"16:9"`).
 * Every method is `this`-free and safe to destructure.
 */
export function createConsulting(format?: ConsultingFormat): ConsultingKit {
  const profile = resolveFormatProfile(format);
  return profile.format === "4:5" ? KIT_4X5 : KIT_16X9;
}
