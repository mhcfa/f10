import {
  assetFile,
  box,
  builtDocument,
  document,
  flex,
  hRule,
  image,
  layer,
  layerItem,
  page,
  row,
  spring,
  stack,
  text,
  theme,
  vRule,
  vSpacer,
} from "f10-engine";
import type { BuiltDocument, NodeSpec } from "f10-engine";

// ── Theme: Warm Archival Linen ───────────────────────────────────────────────

const linenLight = theme({
  colors: {
    paper: "#FAF6EE",
    surface: "#F2EBDD",
    ink: "#1A2E28",
    body: "#30423C",
    muted: "#6B746E",
    subtle: "#92978F",
    gold: "#8F6F42",
    goldLight: "#D7C6A8",
  },
  fonts: {
    serif: ["Newsreader"],
    sans: ["Instrument Sans"],
    mono: ["JetBrains Mono"],
  },
  textStyles: {
    kicker: {
      fontRole: "sans",
      size: 6.8,
      weight: 600,
      leading: 9.5,
      color: "gold",
      letterSpacing: 1.9,
    },
    coverTitle: {
      fontRole: "serif",
      size: 25,
      weight: 400,
      leading: 29,
      color: "ink",
      letterSpacing: 2.8,
    },
    coverSubtitle: {
      fontRole: "sans",
      size: 7.4,
      weight: 500,
      leading: 11,
      color: "muted",
      letterSpacing: 1.8,
    },
    seasonTitle: {
      fontRole: "serif",
      size: 16,
      weight: 400,
      leading: 21,
      italic: true,
      color: "ink",
    },
    epigraph: {
      fontRole: "serif",
      size: 9.8,
      weight: 400,
      leading: 15.2,
      italic: true,
      color: "body",
    },
    pageBrand: {
      fontRole: "serif",
      size: 13,
      weight: 400,
      leading: 16,
      color: "ink",
      letterSpacing: 2.2,
    },
    movement: {
      fontRole: "sans",
      size: 6.9,
      weight: 600,
      leading: 9.5,
      color: "gold",
      letterSpacing: 2.1,
    },
    dishTitle: {
      fontRole: "serif",
      size: 10.6,
      weight: 500,
      leading: 13.5,
      italic: true,
      color: "ink",
    },
    dishNotes: {
      fontRole: "sans",
      size: 7.1,
      weight: 400,
      leading: 9.8,
      color: "muted",
      letterSpacing: 0.25,
    },
    suppLabel: {
      fontRole: "serif",
      size: 8.8,
      weight: 500,
      leading: 11.8,
      color: "ink",
    },
    suppSub: {
      fontRole: "sans",
      size: 6.7,
      weight: 400,
      leading: 9,
      color: "muted",
    },
    priceMono: {
      fontRole: "mono",
      size: 8.2,
      weight: 500,
      leading: 11,
      color: "gold",
      tnum: true,
    },
    pricingLabel: {
      fontRole: "sans",
      size: 6.2,
      weight: 600,
      leading: 8.5,
      color: "muted",
      letterSpacing: 1.3,
    },
    pricingValue: {
      fontRole: "serif",
      size: 12.5,
      weight: 500,
      leading: 15.5,
      color: "ink",
      tnum: true,
    },
    colophon: {
      fontRole: "sans",
      size: 6.3,
      weight: 500,
      leading: 9,
      color: "subtle",
      letterSpacing: 1.1,
    },
    fineNote: {
      fontRole: "serif",
      size: 7.2,
      weight: 400,
      leading: 10.2,
      italic: true,
      color: "muted",
    },
  },
});

// ── Shared Architectural Double Frame for Tall Cards ─────────────────────────

function framedCard(
  content: NodeSpec,
  outerInset = 14,
  innerInset = 18.5,
  contentInset = 32,
): NodeSpec {
  return layer({ label: "card-frame" }, [
    layerItem(
      { inset: outerInset, align: "stretch", valign: "stretch" },
      box({ stroke: { weight: 0.9, color: "gold" } }),
    ),
    layerItem(
      { inset: innerInset, align: "stretch", valign: "stretch" },
      box({ stroke: { weight: 0.45, color: "goldLight" } }),
    ),
    layerItem({ inset: contentInset, align: "stretch", valign: "stretch" }, content),
  ]);
}

function courseEntry(title: string, notes: string): NodeSpec {
  return stack({ gap: 2.2, align: "center" }, [
    text("dishTitle", title, { align: "center" }),
    text("dishNotes", notes, { align: "center" }),
  ]);
}

function movementBlock(
  numeral: string,
  heading: string,
  courses: readonly (readonly [string, string])[],
): NodeSpec {
  return stack({ gap: 8, align: "center" }, [
    text("movement", `${numeral}  ·  ${heading}`, { align: "center" }),
    stack(
      { gap: 9.5, align: "center" },
      courses.map(([dish, notes]) => courseEntry(dish, notes)),
    ),
  ]);
}

function supplementRow(title: string, detail: string, price: string): NodeSpec {
  return stack({ gap: 1.5, align: "stretch" }, [
    row({ gap: 6, valign: "end" }, [
      text("suppLabel", title),
      flex(
        1,
        box(
          { padding: [0, 0, 2.5, 0] },
          hRule({ weight: 0.65, color: "goldLight", style: "dotted" }),
        ),
      ),
      text("priceMono", price),
    ]),
    text("suppSub", detail),
  ]);
}

// ── Page 1: Cover Card (4.75" x 10.5" = 342 x 756pt) ─────────────────────────

const coverPage = page(
  {
    id: "cover",
    size: { width: 342, height: 756 },
    fill: "paper",
    bookmark: "Cover — Atelier Maree",
  },
  framedCard(
    stack({ gap: 0, align: "center", label: "cover-body" }, [
      vSpacer(10),
      text("kicker", "SAN FRANCISCO  ·  EMBARCADERO", { align: "center" }),
      spring(0.65),
      image("maree-crest", { width: 112, height: 112 }),
      vSpacer(28),
      text("coverTitle", "ATELIER MARÉE", { align: "center" }),
      vSpacer(8),
      text("coverSubtitle", "COASTAL BOTANICAL KITCHEN & CELLAR", { align: "center" }),
      vSpacer(24),
      image("maree-divider", { width: 176, height: 11 }),
      vSpacer(24),
      text("seasonTitle", "Autumn Harvest", { align: "center" }),
      vSpacer(5),
      text("kicker", "MENU DÉGUSTATION  ·  SEASON IX", { align: "center" }),
      vSpacer(22),
      box(
        { maxWidth: 236 },
        text(
          "epigraph",
          "Nine movements shaped by cold Pacific tides, dry-farmed coastal orchards, and coastal redwoods over white-oak embers.",
          { align: "center" },
        ),
      ),
      spring(1),
      box({ width: 56 }, hRule({ weight: 0.55, color: "goldLight" })),
      vSpacer(18),
      text("colophon", "CHEF DE CUISINE  CLAIRE VALMONT", { align: "center" }),
      vSpacer(3),
      text("colophon", "HEAD SOMMELIER  HENRI DELACROIX", { align: "center" }),
      vSpacer(8),
      text("colophon", "ONE PIER NORTH  ·  WEDNESDAY THROUGH SUNDAY", { align: "center" }),
    ]),
  ),
);

// ── Page 2: Nine-Course Tasting Menu (4.75" x 10.5" = 342 x 756pt) ──────────

const tastingPage = page(
  {
    id: "tasting",
    size: { width: 342, height: 756 },
    fill: "paper",
    bookmark: "Autumn Tasting Menu",
  },
  framedCard(
    stack({ gap: 0, align: "stretch", label: "tasting-body" }, [
      stack({ gap: 3, align: "center" }, [
        text("pageBrand", "ATELIER MARÉE", { align: "center" }),
        text("kicker", "AUTUMN HARVEST  ·  NINE COURSES", { align: "center" }),
      ]),
      vSpacer(9),
      box({ align: "center" }, image("maree-divider", { width: 164, height: 10 })),
      vSpacer(16),
      movementBlock("I", "PRELUDE", [
        [
          "Tomales Bay Oyster & Green Apple Granita",
          "sea lettuce oil · finger lime · cultured cream",
        ],
        ["Dungeness Crab Tartlet", "smoked trout roe · preserved Meyer lemon · chervil"],
      ]),
      vSpacer(20),
      movementBlock("II", "TIDE & EMBER", [
        ["Hokkaido Scallop Crudo", "roasted kombu dashi · white soy · pickled green strawberry"],
        ["Black Cod Glazed in Koji & Brown Butter", "charred leek heart · coastal matsutake broth"],
        [
          "Red Abalone & Toasted Buckwheat Porridge",
          "kelp butter · crispy shallot · twenty-year Shaoxing",
        ],
      ]),
      vSpacer(20),
      movementBlock("III", "HEARTH", [
        ["Dry-Aged Sonoma Squab", "black mission fig · cacao nib jus · wild fennel pollen"],
        ["White-Oak Roasted Liberty Duck", "quince membrillo · radicchio tardivo · juniper smoke"],
      ]),
      vSpacer(20),
      movementBlock("IV", "SWEET & MIGNARDISES", [
        ["Douglas Fir & Comice Pear Sorbet", "buckwheat tuile · crisp autumn verjus gel"],
        ["Roasted Chestnut & Burnt Honey Mille-Feuille", "Bas-Armagnac caramel · Douglas fir ash"],
      ]),
      spring(1),
      box(
        {
          fill: "surface",
          stroke: { weight: 0.5, color: "goldLight" },
          padding: [8, 12],
          align: "stretch",
        },
        stack({ gap: 5.5, align: "stretch" }, [
          text("kicker", "OPTIONAL CELLAR & TABLE SUPPLEMENTS", { align: "center" }),
          supplementRow(
            "Kaluga Hybrid Caviar (15g)",
            "warm buckwheat blini · cultured Marin butter",
            "+$48",
          ),
          supplementRow(
            "Shaved Alba White Truffle",
            "table-side over red abalone & buckwheat porridge",
            "+$65",
          ),
        ]),
      ),
      vSpacer(11),
      box(
        {
          stroke: { top: { weight: 0.75, color: "gold" }, bottom: { weight: 0.75, color: "gold" } },
          padding: [8, 4],
          align: "stretch",
        },
        row({ gap: 0, valign: "stretch" }, [
          flex(
            1,
            stack({ gap: 2, align: "center" }, [
              text("pricingLabel", "TASTING", { align: "center" }),
              text("pricingValue", "$215", { align: "center" }),
            ]),
          ),
          vRule({ weight: 0.5, color: "goldLight" }),
          flex(
            1,
            stack({ gap: 2, align: "center" }, [
              text("pricingLabel", "RESERVE WINE", { align: "center" }),
              text("pricingValue", "$145", { align: "center" }),
            ]),
          ),
          vRule({ weight: 0.5, color: "goldLight" }),
          flex(
            1,
            stack({ gap: 2, align: "center" }, [
              text("pricingLabel", "BOTANICAL 0%", { align: "center" }),
              text("pricingValue", "$95", { align: "center" }),
            ]),
          ),
        ]),
      ),
      vSpacer(8),
      text("fineNote", "20% service included · Dietary adaptations welcomed", { align: "center" }),
    ]),
    12,
    16,
    26,
  ),
);

const tastingMenuDoc: BuiltDocument = builtDocument({
  spec: document({
    metadata: {
      title: "Atelier Maree — Autumn Tasting Menu",
      author: "Atelier Maree San Francisco",
      subject: "Fine-dining coastal tasting menu",
    },
    defaultPageSize: { width: 342, height: 756 },
    themes: {
      linenLight,
    },
    defaultTheme: "linenLight",
    pages: [coverPage, tastingPage],
  }),
  assets: {
    "maree-crest": assetFile("assets/maree-crest.svg"),
    "maree-divider": assetFile("assets/maree-divider.svg"),
  },
});

export default tastingMenuDoc;
