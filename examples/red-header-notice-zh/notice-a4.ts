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
  pageNumber,
  pageSize,
  row,
  span,
  spring,
  stack,
  text,
  theme,
  vSpacer,
} from "f10-engine";
import type { BuiltDocument } from "f10-engine";

// ── GB/T 9704-2012 红头文件 Theme ─────────────────────────────────────────────
const redHeaderTheme = theme({
  colors: {
    paper: "#FFFFFF",
    red: "#CC0000",
    ink: "#141414",
    muted: "#3A3A3A",
  },
  fonts: {
    serif: ["Noto Serif CJK SC"],
    sans: ["Noto Sans CJK SC"],
    mono: ["JetBrains Mono", "Noto Serif CJK SC"],
  },
  textStyles: {
    copyNum: {
      fontRole: "mono",
      size: 11.5,
      weight: 400,
      leading: 15,
      color: "ink",
      letterSpacing: 0.6,
      tnum: true,
    },
    urgency: {
      fontRole: "sans",
      size: 12.5,
      weight: 700,
      leading: 16,
      color: "ink",
      letterSpacing: 4,
    },
    redBanner: {
      fontRole: "serif",
      size: 32,
      weight: 700,
      leading: 38,
      color: "red",
      letterSpacing: 3.4,
    },
    docNumber: {
      fontRole: "serif",
      size: 12.5,
      weight: 400,
      leading: 16,
      color: "ink",
      letterSpacing: 0.4,
    },
    docTitle: {
      fontRole: "serif",
      size: 18.5,
      weight: 700,
      leading: 26,
      color: "ink",
      letterSpacing: 0.6,
    },
    body: {
      fontRole: "serif",
      size: 12,
      weight: 400,
      leading: 19.5,
      color: "ink",
    },
    signoff: {
      fontRole: "serif",
      size: 12,
      weight: 400,
      leading: 20,
      color: "ink",
      letterSpacing: 0.4,
    },
    imprint: {
      fontRole: "serif",
      size: 10.5,
      weight: 400,
      leading: 15,
      color: "ink",
    },
    pageNum: {
      fontRole: "serif",
      size: 10.5,
      weight: 400,
      leading: 14,
      color: "muted",
      tnum: true,
    },
  },
});

const INDENT = "\u3000\u3000";

function headingItem(heading: string, content: string) {
  return text("body", [INDENT, span({ fontRole: "sans", weight: 700 }, heading), content]);
}

// ── Page 1: 红头文件 (A4, GB/T 9704-2012 版心 156mm = 442.2pt) ───────────────

const redHeaderBlock = stack({ gap: 0, align: "stretch", label: "red-header" }, [
  // Top-left copy number & urgency mark
  stack({ gap: 3, align: "start", label: "meta-top-left" }, [
    text("copyNum", "000001"),
    text("urgency", "特急"),
  ]),

  vSpacer(10),

  // Giant red issuing-organization banner (发文机关标志)
  text("redBanner", "星云数字科技有限公司文件", { align: "center", label: "issuer-banner" }),

  vSpacer(14),

  // Document reference number with canonical hexagonal brackets 〔 〕 (发文字号)
  text("docNumber", "星云办发〔2026〕18号", { align: "center", label: "doc-number" }),

  vSpacer(8),

  // Iconic red separator rule with centered five-pointed red star (版头分隔线)
  row({ gap: 7, valign: "center", label: "red-star-divider" }, [
    flex(1, hRule({ weight: 2.2, color: "red" })),
    image("redStar", { width: 13, height: 13, fit: "contain" }),
    flex(1, hRule({ weight: 2.2, color: "red" })),
  ]),
]);

const mainBodyBlock = stack({ gap: 0, align: "stretch", label: "main-body" }, [
  // Document title (公文标题)
  text("docTitle", "关于全面升级办公室现磨咖啡供应\n及规范午间静默休整秩序的通知", {
    align: "center",
    label: "doc-title",
  }),

  vSpacer(12),

  // Addressee (主送机关)
  text("body", "公司各研发中心、各职能部门：", { label: "addressee" }),

  vSpacer(4),

  // Body paragraphs (正文)
  stack({ gap: 3, align: "stretch", label: "paragraphs" }, [
    text(
      "body",
      `${INDENT}为进一步提升全体员工日常工作幸福感与研发产出质量，切实解决高峰时段茶水间排队拥堵、咖啡豆仓告急及午休环境嘈杂等突出问题，经公司行政与后勤联席会议研究决定，现就有关事项通知如下：`,
    ),
    headingItem(
      "一、全面升级茶水间现磨咖啡保障标准。",
      "自2026年12月15日起，各楼层茶水间统一增配双锅炉商用咖啡机一台，每日上午8时30分前完成中深烘及浅烘拼配豆双仓补给；严禁仅余最后一杯豆量而不上报后勤群之行为。",
    ),
    headingItem(
      "二、严格落实午间“静默休整”工作机制。",
      "每日12时30分至13时45分为全公司统一午休静默时段。其间办公区照明自动调至柔和模式，各团队原则上不得安排非紧急评审会议，机械键盘应自觉切换静音模式或暂停高强度敲击。",
    ),
    headingItem(
      "三、建立异常反馈与常态化巡检制度。",
      "请各部门指定一名“风味联络员”，每周五17时前通过内部行政工单系统汇总咖啡豆偏好及设备运行情况；行政保障部须在收到报修后30分钟内响应处置。",
    ),
    text("body", `${INDENT}特此通知。`),
  ]),
]);

// Issuer signature + date overlapped by translucent vector red circular seal (骑年压月)
const signoffWithSeal = row({ justify: "end", label: "signoff-row" }, [
  box(
    { width: 204, height: 116, label: "seal-layer-box" },
    layer([
      layerItem(
        { align: "center", valign: "center", inset: [0, 0, 10, 0] },
        stack({ gap: 4, align: "center" }, [
          text("signoff", "星云数字科技有限公司", { align: "center" }),
          text("signoff", "2026年12月8日", { align: "center" }),
        ]),
      ),
      layerItem(
        { align: "center", valign: "center" },
        image("redSeal", { width: 112, height: 112, fit: "contain" }),
      ),
    ]),
  ),
]);

// Classic GB/T 9704-2012 bottom imprint block (版记)
const imprintBlock = stack({ gap: 0, align: "stretch", label: "imprint-block" }, [
  hRule({ weight: 1.2, color: "ink" }),
  box(
    { padding: [5, 8], align: "stretch" },
    text("imprint", "抄送：公司董事会、产品研发委员会、茶水间风味体验小组。"),
  ),
  hRule({ weight: 0.5, color: "ink" }),
  box(
    { padding: [5, 8], align: "stretch" },
    row({ justify: "space-between", valign: "center" }, [
      text("imprint", "星云数字科技有限公司综合行政部"),
      text("imprint", "2026年12月8日印发"),
    ]),
  ),
  hRule({ weight: 1.2, color: "ink" }),
]);

const noticePage = page(
  {
    id: "p1",
    fill: "paper",
    bookmark: "星云办发〔2026〕18号 — 咖啡供应及午休秩序通知",
  },
  box(
    {
      // GB/T 9704-2012 horizontal margins: 28mm left (79.4pt), 26mm right (73.7pt) -> 156mm 版心
      padding: [66, 73.7, 50, 79.4],
      align: "stretch",
      valign: "stretch",
      label: "a4-banxin",
    },
    stack({ gap: 0, align: "stretch" }, [
      redHeaderBlock,
      vSpacer(16),
      mainBodyBlock,
      vSpacer(8),
      signoffWithSeal,
      spring(1, "imprint-spring"),
      imprintBlock,
      vSpacer(14),
      text("pageNum", ["— ", pageNumber(), " —"], { align: "center", label: "page-number" }),
    ]),
  ),
);

const spec = document({
  metadata: {
    title: "星云数字科技有限公司文件 — 星云办发〔2026〕18号",
    author: "星云数字科技有限公司综合行政部",
    subject: "简体中文 A4 红头文件版式示例",
    keywords: ["f10", "红头文件", "GB/T 9704-2012", "A4", "CJK"],
  },
  defaultPageSize: pageSize("A4"),
  themes: {
    redHeader: redHeaderTheme,
  },
  defaultTheme: "redHeader",
  pages: [noticePage],
});

const doc: BuiltDocument = builtDocument({
  spec,
  assets: {
    redStar: assetFile("assets/red-star.svg"),
    redSeal: assetFile("assets/red-seal.svg"),
  },
});

export default doc;
