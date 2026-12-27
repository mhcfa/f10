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
  page,
  pageSize,
  pt,
  row,
  solidBorder,
  span,
  spring,
  stack,
  table,
  tableCell,
  tableColumn,
  tableHeaderRow,
  tableRow,
  text,
  theme,
} from "f10-engine";
import type { BuiltDocument, NodeSpec } from "f10-engine";

// ── Heritage Cantonese Letterpress Theme (Two-Color Jade & Vermilion) ────────

const dimSumTheme = theme({
  colors: {
    paper: "#FAF4E6",
    surface: "#F2E9D4",
    surfaceLight: "#FDFBF5",
    jade: "#185A44",
    jadeSoft: "#E7F0EA",
    vermilion: "#B82A24",
    vermilionSoft: "#FBECE9",
    gold: "#A67C37",
    goldSoft: "#F6ECD7",
    ink: "#1E221F",
    body: "#303632",
    muted: "#5C645E",
    border: "#7B9889",
    borderSoft: "#CBD6CE",
    white: "#FFFFFF",
  },
  fonts: {
    kai: ["LXGW WenKai TC", "Newsreader"],
    serif: ["Noto Serif CJK HK", "Newsreader"],
    sans: ["Instrument Sans", "Noto Sans CJK HK"],
    mono: ["JetBrains Mono", "Noto Sans CJK HK"],
  },
  textStyles: {
    brandZh: {
      fontRole: "kai",
      size: 21.5,
      weight: 700,
      leading: 24,
      color: "jade",
      letterSpacing: 2.2,
    },
    brandEn: {
      fontRole: "sans",
      size: 7.2,
      weight: 600,
      leading: 9.5,
      color: "gold",
      letterSpacing: 1.5,
    },
    sheetBadge: {
      fontRole: "kai",
      size: 12,
      weight: 700,
      leading: 14.5,
      color: "white",
      letterSpacing: 1.4,
    },
    sheetSub: {
      fontRole: "sans",
      size: 6.5,
      weight: 600,
      leading: 8.8,
      color: "vermilion",
      letterSpacing: 1.1,
    },
    fieldLabel: {
      fontRole: "sans",
      size: 7.1,
      weight: 700,
      leading: 9.5,
      color: "jade",
    },
    fieldSub: {
      fontRole: "sans",
      size: 6.4,
      weight: 400,
      leading: 8.8,
      color: "muted",
    },
    tierCode: {
      fontRole: "kai",
      size: 8.6,
      weight: 700,
      leading: 10.5,
      color: "white",
    },
    tierPrice: {
      fontRole: "mono",
      size: 7.6,
      weight: 600,
      leading: 10,
      color: "ink",
      tnum: true,
    },
    trolleyPrice: {
      fontRole: "mono",
      size: 7.2,
      weight: 600,
      leading: 9.4,
      color: "vermilion",
      tnum: true,
    },
    catZh: {
      fontRole: "kai",
      size: 9.6,
      weight: 700,
      leading: 11.8,
      color: "white",
      letterSpacing: 0.9,
    },
    catEn: {
      fontRole: "sans",
      size: 6.5,
      weight: 600,
      leading: 9,
      color: "goldSoft",
      letterSpacing: 1,
    },
    tblHeader: {
      fontRole: "sans",
      size: 6.3,
      weight: 700,
      leading: 8.2,
      color: "jade",
    },
    dishCode: {
      fontRole: "mono",
      size: 6.6,
      weight: 500,
      leading: 8.8,
      color: "muted",
      tnum: true,
    },
    dishZh: {
      fontRole: "serif",
      size: 7.8,
      weight: 700,
      leading: 9.8,
      color: "ink",
    },
    dishEn: {
      fontRole: "sans",
      size: 6.2,
      weight: 400,
      leading: 8.5,
      color: "muted",
    },
    tierTag: {
      fontRole: "kai",
      size: 7.8,
      weight: 700,
      leading: 9.4,
      color: "vermilion",
    },
    tierTagJade: {
      fontRole: "kai",
      size: 7.8,
      weight: 700,
      leading: 9.4,
      color: "jade",
    },
    stubTitle: {
      fontRole: "sans",
      size: 7.2,
      weight: 700,
      leading: 9.5,
      color: "vermilion",
      letterSpacing: 0.8,
    },
    stubMeta: {
      fontRole: "sans",
      size: 6.8,
      weight: 500,
      leading: 9.5,
      color: "body",
    },
    footnote: {
      fontRole: "sans",
      size: 6.4,
      weight: 400,
      leading: 9,
      color: "muted",
    },
  },
  tableStyles: {
    dimSumGrid: {
      cellPadding: [4.2, 4.5],
      headerPadding: [3.6, 4.5],
      valign: "center",
      textStyle: "dishZh",
      headerTextStyle: "tblHeader",
      headerFill: "jadeSoft",
      baseFill: "paper",
      stripeFill: "#F5EEE0",
      topRule: solidBorder(0.65, "jade"),
      headerBottom: solidBorder(0.65, "jade"),
      rowRule: solidBorder(0.35, "borderSoft"),
      bottomRule: solidBorder(0.8, "jade"),
      colRule: solidBorder(0.35, "borderSoft"),
    },
  },
});

// ── Reusable Dim Sum Sheet Helpers ───────────────────────────────────────────

type TierKey = "小" | "中" | "大" | "特" | "頂";

interface DimSumItem {
  readonly code: string;
  readonly zh: string;
  readonly en: string;
  readonly tier: TierKey;
  readonly signature?: boolean;
}

function checkItem(zh: string, en: string): NodeSpec {
  return row({ gap: 3.5, valign: "center" }, [
    box({
      width: 7.5,
      height: 7.5,
      fill: "surfaceLight",
      stroke: { weight: 0.75, color: "jade" },
      radius: 1,
    }),
    text("fieldLabel", [
      zh,
      span({ fontRole: "sans", size: 6.2, weight: 400, color: "muted" }, ` ${en}`),
    ]),
  ]);
}

function writeBlank(widthPt: number): NodeSpec {
  return box({
    width: widthPt,
    height: 11,
    fill: "surfaceLight",
    stroke: { bottom: { weight: 0.7, color: "jade" } },
  });
}

function tierPill(tier: TierKey, en: string, price: string, badgeColor: string): NodeSpec {
  return box(
    {
      fill: "surfaceLight",
      stroke: { weight: 0.55, color: "border" },
      radius: 2.5,
      padding: [3.5, 5],
      align: "stretch",
    },
    row({ gap: 4.5, valign: "center", justify: "space-between" }, [
      row({ gap: 3.5, valign: "center" }, [
        box(
          {
            width: 15,
            height: 14,
            fill: badgeColor,
            radius: 2,
            align: "center",
            valign: "center",
          },
          text("tierCode", tier, { align: "center" }),
        ),
        text("fieldSub", en),
      ]),
      text("tierPrice", price),
    ]),
  );
}

function dimSumSection(titleZh: string, titleEn: string, items: readonly DimSumItem[]): NodeSpec {
  return stack({ gap: 0, align: "stretch" }, [
    box(
      {
        fill: "jade",
        padding: [3.2, 6],
        align: "stretch",
      },
      row({ gap: 6, valign: "center", justify: "space-between" }, [
        text("catZh", titleZh),
        text("catEn", titleEn),
      ]),
    ),
    table({
      tableStyle: "dimSumGrid",
      columns: [
        tableColumn(pt(24), { align: "center", textStyle: "dishCode" }),
        tableColumn(fr(1), { align: "start" }),
        tableColumn(pt(21), { align: "center" }),
        tableColumn(pt(27), { align: "center", fill: "surfaceLight" }),
      ],
      headers: [tableHeaderRow(["編號", "點心 / DISH", "級", "數量"])],
      rows: items.map((item) => {
        const isPremium = item.tier === "特" || item.tier === "頂";
        return tableRow([
          item.code,
          tableCell([
            item.zh,
            item.signature
              ? span({ fontRole: "sans", size: 6.1, weight: 700, color: "vermilion" }, " [薦]")
              : "",
            span({ fontRole: "sans", size: 6.1, weight: 400, color: "muted" }, `  ${item.en}`),
          ]),
          tableCell(item.tier, { textStyle: isPremium ? "tierTag" : "tierTagJade" }),
          tableCell("", { fill: "surfaceLight" }),
        ]);
      }),
    }),
  ]);
}

// ── Page 1: Bilingual Cantonese Dim Sum Tick-Sheet (A4 Portrait) ─────────────

const steamedItems: readonly DimSumItem[] = [
  { code: "A01", zh: "翡翠蝦餃皇", en: "Crystal Har Gow", tier: "頂", signature: true },
  { code: "A02", zh: "蟹籽鮮蝦燒賣", en: "Pork & Shrimp Siu Mai", tier: "大", signature: true },
  { code: "A03", zh: "蜜汁叉燒包", en: "BBQ Pork Steamed Buns", tier: "中" },
  { code: "A04", zh: "百合醬蒸鳳爪", en: "Black Bean Phoenix Claws", tier: "大" },
  { code: "A05", zh: "蒜蓉豉汁排骨", en: "Steamed Pork Spareribs", tier: "大" },
  { code: "A06", zh: "鮑汁鮮竹卷", en: "Abalone Tofu Skin Roll", tier: "特" },
  { code: "A07", zh: "潮州蒸粉果", en: "Chiu Chow Dumplings", tier: "中" },
  { code: "A08", zh: "荷葉糯米雞", en: "Lotus Leaf Sticky Rice", tier: "特" },
  { code: "A09", zh: "黑松露野菌餃", en: "Black Truffle Wild Mushroom", tier: "頂" },
];

const riceRollItems: readonly DimSumItem[] = [
  { code: "B01", zh: "韭黃鮮蝦腸粉", en: "King Prawn Rice Roll", tier: "特", signature: true },
  { code: "B02", zh: "蜜汁叉燒腸粉", en: "Roast Char Siu Rice Roll", tier: "大" },
  { code: "B03", zh: "脆皮炸兩腸粉", en: "Crispy Dough Rice Roll", tier: "中" },
  { code: "B04", zh: "香茜牛肉腸粉", en: "Beef & Cilantro Rice Roll", tier: "大" },
  { code: "B05", zh: "蔥花石磨齋腸", en: "Scallion Plain Rice Roll", tier: "小" },
];

const congeeItems: readonly DimSumItem[] = [
  { code: "C01", zh: "皮蛋瘦肉粥", en: "Century Egg & Pork Congee", tier: "中" },
  { code: "C02", zh: "荔灣艇仔粥", en: "Cantonese Sampan Congee", tier: "大" },
  { code: "C03", zh: "瑤柱滑雞粥", en: "Dried Scallop Chicken Congee", tier: "特" },
];

const crispItems: readonly DimSumItem[] = [
  { code: "D01", zh: "香煎臘味蘿蔔糕", en: "Pan-Fried Turnip Cake", tier: "中", signature: true },
  { code: "D02", zh: "牛油酥皮蛋撻", en: "Flaky Custard Egg Tarts", tier: "中", signature: true },
  { code: "D03", zh: "蜂巢荔蓉芋角", en: "Honeycomb Taro Puffs", tier: "大" },
  { code: "D04", zh: "鮮蝦脆腐皮卷", en: "Crisp Shrimp Bean Curd", tier: "特" },
  { code: "D05", zh: "安蝦鹹水角", en: "Glutinous Ham Sui Gok", tier: "小" },
  { code: "D06", zh: "冰火鮮奶菠蘿包", en: "Butter Pineapple Buns", tier: "中" },
];

const noodleGreenItems: readonly DimSumItem[] = [
  { code: "E01", zh: "乾炒牛河", en: "Wok-Seared Beef Chow Fun", tier: "頂" },
  { code: "E02", zh: "豉油皇炒麵", en: "Supreme Soy Sauce Noodles", tier: "大" },
  { code: "E03", zh: "鮮蝦雲吞幼麵", en: "Shrimp Wonton Egg Noodles", tier: "大" },
  { code: "E04", zh: "蠔油白灼芥蘭", en: "Poached Gai Lan · Oyster", tier: "中" },
  { code: "E05", zh: "蒜蓉清炒豆苗", en: "Garlic Pea Shoots", tier: "特" },
];

const dessertItems: readonly DimSumItem[] = [
  { code: "F01", zh: "黃金流沙奶黃包", en: "Molten Salted Yolk Buns", tier: "大", signature: true },
  { code: "F02", zh: "楊枝甘露", en: "Chilled Mango Pomelo Sago", tier: "特" },
  { code: "F03", zh: "桂花杞子凍糕", en: "Osmanthus Wolfberry Jelly", tier: "小" },
  { code: "F04", zh: "順德薑撞雙皮奶", en: "Ginger Double-Skin Milk", tier: "中" },
  { code: "F05", zh: "十年陳皮紅豆沙", en: "Aged Peel Red Bean Soup", tier: "小" },
  { code: "F06", zh: "椰汁千層馬蹄糕", en: "Coconut Water Chestnut Cake", tier: "小" },
];

const orderSheetPage = page(
  {
    id: "order-sheet",
    size: pageSize("A4", "portrait"),
    fill: "paper",
    bookmark: "點心紙 — Dim Sum Order Sheet",
  },
  layer({ label: "dimsum-sheet-root" }, [
    // Classic Cantonese double hairline frame
    layerItem(
      { inset: 14, align: "stretch", valign: "stretch" },
      box({ stroke: { weight: 1.4, color: "jade" } }),
    ),
    layerItem(
      { inset: 17.5, align: "stretch", valign: "stretch" },
      box({ stroke: { weight: 0.45, color: "jade" } }),
    ),
    // Main tick-sheet content
    layerItem(
      { inset: [24, 26, 22, 26], align: "stretch", valign: "stretch" },
      stack({ gap: 7, align: "stretch", label: "sheet-content" }, [
        // Letterhead
        row({ gap: 10, valign: "center", justify: "space-between" }, [
          row({ gap: 9, valign: "center" }, [
            image("jade-pavilion-seal", { width: 42, height: 42 }),
            stack({ gap: 2.5 }, [
              text("brandZh", "翡翠軒茶樓"),
              text("brandEn", "JADE PAVILION TEAHOUSE  ·  EST. 1968  ·  港式手工現蒸點心"),
            ]),
          ]),
          stack({ gap: 3, align: "end" }, [
            box(
              {
                fill: "vermilion",
                radius: 2.5,
                padding: [3.5, 10],
              },
              text("sheetBadge", "早午茶點心紙"),
            ),
            text("sheetSub", "DIM SUM TICK SHEET"),
          ]),
        ]),
        // Guest / Table / Tea Selection Bar
        box(
          {
            fill: "surface",
            stroke: { weight: 0.7, color: "jade" },
            padding: [6, 9],
            align: "stretch",
          },
          stack({ gap: 5.5, align: "stretch" }, [
            row({ gap: 10, valign: "center" }, [
              row({ gap: 4, valign: "center" }, [text("fieldLabel", "枱號 Table"), writeBlank(34)]),
              row({ gap: 4, valign: "center" }, [
                text("fieldLabel", "人數 Guests"),
                writeBlank(24),
              ]),
              row({ gap: 4, valign: "center" }, [text("fieldLabel", "日期 Date"), writeBlank(54)]),
              row({ gap: 4, valign: "center" }, [text("fieldLabel", "侍應 Staff"), writeBlank(44)]),
            ]),
            hRule({ weight: 0.4, color: "borderSoft" }),
            row({ gap: 10, valign: "center" }, [
              text("fieldLabel", "茗茶 Tea ($3.50/位):"),
              checkItem("普洱", "Pu-erh"),
              checkItem("鐵觀音", "Tieguanyin"),
              checkItem("香片", "Jasmine"),
              checkItem("菊花", "Chrysanthemum"),
              checkItem("壽眉", "Shoumei"),
            ]),
          ]),
        ),
        // 5-tier price legend bar
        grid({ cols: 5, gap: 6 }, [
          tierPill("小", "Small", "$5.80", "jade"),
          tierPill("中", "Med", "$6.80", "jade"),
          tierPill("大", "Large", "$7.80", "jade"),
          tierPill("特", "Spec", "$9.20", "vermilion"),
          tierPill("頂", "Chef", "$11.50", "vermilion"),
        ]),
        // Main 2-column dim sum tick matrix
        grid({ cols: 2, colGap: 12, rowGap: 0, align: "stretch", valign: "start" }, [
          stack({ gap: 8, align: "stretch", label: "left-col" }, [
            dimSumSection("蒸籠點心", "STEAMED BASKETS", steamedItems),
            dimSumSection("布拉腸粉", "SILKY RICE ROLLS", riceRollItems),
            dimSumSection("養生粥品", "SLOW CONGEE", congeeItems),
          ]),
          stack({ gap: 8, align: "stretch", label: "right-col" }, [
            dimSumSection("煎炸烤焗", "PAN-FRIED & CRISP", crispItems),
            dimSumSection("廣式粉麵時蔬", "NOODLES & GREENS", noodleGreenItems),
            dimSumSection("傳統糖水甜品", "CLASSIC DESSERTS", dessertItems),
          ]),
        ]),
        // Chef's Seasonal Steamer Trolley Specials Strip
        box(
          {
            fill: "vermilionSoft",
            stroke: { weight: 0.65, color: "vermilion" },
            padding: [6, 9],
            align: "stretch",
          },
          stack({ gap: 4.5, align: "stretch" }, [
            row({ gap: 6, valign: "center", justify: "space-between" }, [
              text("stubTitle", "主廚時令推車精選 · CHEF'S SEASONAL TROLLEY SPECIALS"),
              text("fieldSub", "限量現做 · 售完即止"),
            ]),
            grid({ cols: 4, gap: 8 }, [
              stack({ gap: 1.2 }, [
                row({ gap: 4, valign: "center", justify: "space-between" }, [
                  text("dishZh", "原隻鮑魚燒賣"),
                  text("trolleyPrice", "$13.8"),
                ]),
                text("dishEn", "Abalone Siu Mai (2pc)  [  ]"),
              ]),
              stack({ gap: 1.2 }, [
                row({ gap: 4, valign: "center", justify: "space-between" }, [
                  text("dishZh", "鮮拆蟹肉灌湯餃"),
                  text("trolleyPrice", "$14.5"),
                ]),
                text("dishEn", "Crab Soup Dumpling  [  ]"),
              ]),
              stack({ gap: 1.2 }, [
                row({ gap: 4, valign: "center", justify: "space-between" }, [
                  text("dishZh", "古法黑糖馬拉糕"),
                  text("trolleyPrice", "$7.8"),
                ]),
                text("dishEn", "Brown Sugar Cake  [  ]"),
              ]),
              stack({ gap: 1.2 }, [
                row({ gap: 4, valign: "center", justify: "space-between" }, [
                  text("dishZh", "妙齡玻璃乳鴿"),
                  text("trolleyPrice", "$19.5"),
                ]),
                text("dishEn", "Crispy Roast Squab  [  ]"),
              ]),
            ]),
          ]),
        ),
        spring(1),
        // Perforated Kitchen Stub
        stack({ gap: 4.5, align: "stretch", label: "kitchen-stub" }, [
          row({ gap: 6, valign: "center" }, [
            image("scissors", { width: 15, height: 10 }),
            flex(1, hRule({ weight: 0.75, color: "vermilion", style: "dashed" })),
            text("stubTitle", "廚房核單聯 · KITCHEN TALLY STUB"),
            flex(1, hRule({ weight: 0.75, color: "vermilion", style: "dashed" })),
          ]),
          box(
            {
              fill: "surface",
              stroke: { weight: 0.6, color: "border" },
              padding: [5.5, 9],
              align: "stretch",
            },
            row({ gap: 8, valign: "center", justify: "space-between" }, [
              row({ gap: 4, valign: "center" }, [text("fieldLabel", "枱號"), writeBlank(28)]),
              row({ gap: 7, valign: "center" }, [
                text("stubMeta", "小 ___"),
                text("stubMeta", "中 ___"),
                text("stubMeta", "大 ___"),
                text("stubMeta", "特 ___"),
                text("stubMeta", "頂 ___"),
                text("stubMeta", "茶位 ___ 位"),
              ]),
              box(
                {
                  fill: "surfaceLight",
                  stroke: { weight: 0.65, color: "vermilion", style: "dashed" },
                  padding: [3, 9],
                },
                text("stubMeta", "收銀蓋章 · CASHIER"),
              ),
            ]),
          ),
          row({ gap: 8, valign: "center", justify: "space-between" }, [
            text("footnote", "請在右側方格以鉛筆填寫份數（1、2…） · [薦] 標誌為主廚招牌現蒸點心"),
            text("footnote", "早茶供應時間 08:00–14:30 · 另收 10% 服務費"),
          ]),
        ]),
      ]),
    ),
    // Translucent vermilion rubber table stamp overlaid on right of guest strip
    layerItem(
      { align: "end", valign: "start", inset: [71, 34, 0, 0] },
      image("table-stamp-zh", { width: 88, height: 50 }),
    ),
  ]),
);

const dimSumDoc: BuiltDocument = builtDocument({
  spec: document({
    metadata: {
      title: "翡翠軒茶樓 — 港式點心紙",
      author: "Jade Pavilion Teahouse",
      subject: "Bilingual Cantonese Traditional Chinese dim sum tick-sheet",
    },
    defaultPageSize: pageSize("A4", "portrait"),
    themes: { dimSum: dimSumTheme },
    defaultTheme: "dimSum",
    pages: [orderSheetPage],
  }),
  assets: {
    "jade-pavilion-seal": assetFile("assets/jade-pavilion-seal.svg"),
    "table-stamp-zh": assetFile("assets/table-stamp-zh.svg"),
    scissors: assetFile("assets/scissors.svg"),
  },
  fonts: [fontDir("fonts")],
});

export default dimSumDoc;
