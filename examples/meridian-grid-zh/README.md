# 子午电网系统 (`f10` 自包含中文示例集)

虚构发行人（`NYSE: MGS` / 子午电网系统股份有限公司）的三份简体中文交付物，共享 `data.ts` 单一数据源、原生可组合架构图（`architecture-diagram.ts`）、本地 `assets/` 图文素材以及 `fonts/` 可变子集化中文字体（SIL OFL 1.1），零系统字体依赖即可复现编译。

## 交付物清单

| 文件                  | 版式                    | 样式构建                      | 说明                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| :-------------------- | :---------------------- | :---------------------------- | :------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `deck-16x9.ts`        | `16:9` (`960x540pt`)    | 核心 `f10-engine` + 本地辅助  | 20 页咨询级投委会演示文稿：全出血摄影封面、全浅色内页与无卡片细线版式、等宽数字无衬线（`Instrument Sans` + `Noto Sans CJK SC`，零等宽字体）、可点击目录、浅色建筑风格分隔页与实景硬件图、紧凑 KPI 指标带与三栏执行摘要、成对附表、全部 17 类图表预设（含 `stackedArea` 规模与 100% 占比、`stackedHorizontalBars` 段内标签与双向堆叠、`pie` / `donut` 极坐标占比与中心指标、4 阶段分部毛利 `sankey`、5 阶段合并损益至 FCF `sankey` 搭配每 $100 营收转化拆解栏、`groupedTreemap` 损益成本分配与 `treemap` 全球主要电网订单分布、`scatter` / `bubble` 与 XY 叠加标记）与全宽四维平台架构与现金流转化原生可组合架构图（`diagram`）、披露页 |
| `brief-4x5.ts`        | `4:5` (`540x675pt`)     | 核心 `f10-engine` + 本地辅助  | 8 页竖版执行摘要简报：全出血摄影封面、全浅色无卡片内页与细线分隔、等宽数字无衬线排版、KPI 与支柱、双紧凑柱图、横向堆叠收入结构与双向利润率拆解、堆叠面积营收规模与 4 阶段分部毛利流向 `sankey`、区域电网 `groupedTreemap` 与同业股权市值池 `treemap`、损益瀑布图与足球场估值图、情景路径与同业速览                                                                                                                                                                                                                                                                                                                                     |
| `tearsheet-letter.ts` | US Letter (`612x792pt`) | 核心 `f10-engine`（自建主题） | 5 页编辑风格股票研究简报：自建 `theme()` 混排 `Newsreader` / 等宽数字 `Instrument Sans` 与 `Noto CJK SC`（无卡片白框、零等宽字体），涵盖 `timelineBars`、`multiScenarioLines`、`varianceBridge`、全宽 5 阶段 FY26E 损益至 FCF `sankey`、成对 `stackedArea` 营收规模及 100% 结构演变、全宽损益 `groupedTreemap`、区域电网 `groupedTreemap`、同业市值池 `treemap`，以及第 5 页平台技术栈摘要表、竖版四维架构与价值链原生可组合架构图（`diagram`、`edge`、`bus`）及重要披露                                                                                                                                                               |

## 字体来源与子集化

`fonts/` 包含 3 个单区域简体中文可变 `.ttf` 子集（源自上游 `notofonts/noto-cjk` `f8d157532fbf` `Variable/TTF`，许可证见 `fonts/OFL-NotoCJK.txt`）：

- `NotoSansCJKsc-VF.ttf` — `Noto Sans CJK SC`（`wght` `100..=900`，默认 `400`）
- `NotoSansMonoCJKsc-VF.ttf` — `Noto Sans Mono CJK SC`（`wght` `400..=700`，默认 `400`，保留用于多字族加载测试）
- `NotoSerifCJKsc-VF.ttf` — `Noto Serif CJK SC`（`wght` `200..=900`，默认 `400`）

仅保留示例 `.ts` / `.svg` 中出现的全部 Unicode 码位、基础可打印 ASCII (`U+0020–U+007E`) 与常用标点（`U+00A0`、`‘’“”…`）；其中 `NotoSansCJKsc-VF.ttf` 与 `NotoSerifCJKsc-VF.ttf` 在子集化后通过 `fontTools.varLib.instancer` 将 `wght` 默认轴原点重设为 `400`（`updateFontNames=True`），使未显式指定 `font-weight` 的 SVG `<text>` 在 `usvg` 下按常规字重渲染。若修改中文文案并出现 `MISSING_GLYPH`，请使用 `fontTools` 重新生成对应 `.ttf` 子集。

## 命令

先在仓库根目录构建一次 `f10`（`pnpm build`），随后通过 `./dist/node/bin.js`（需 Node `>=22.18.0`；`out/` 已被 gitignore）执行：

```bash
# 布局检查
./dist/node/bin.js check examples/meridian-grid-zh/deck-16x9.ts --font-dir examples/meridian-grid-zh/fonts -f summary
./dist/node/bin.js check examples/meridian-grid-zh/brief-4x5.ts --font-dir examples/meridian-grid-zh/fonts -f summary
./dist/node/bin.js check examples/meridian-grid-zh/tearsheet-letter.ts --font-dir examples/meridian-grid-zh/fonts -f summary

# 渲染 PDF
./dist/node/bin.js render examples/meridian-grid-zh/deck-16x9.ts --font-dir examples/meridian-grid-zh/fonts -o examples/meridian-grid-zh/out/deck-16x9.pdf
./dist/node/bin.js render examples/meridian-grid-zh/brief-4x5.ts --font-dir examples/meridian-grid-zh/fonts -o examples/meridian-grid-zh/out/brief-4x5.pdf
./dist/node/bin.js render examples/meridian-grid-zh/tearsheet-letter.ts --font-dir examples/meridian-grid-zh/fonts -o examples/meridian-grid-zh/out/tearsheet-letter.pdf

# 渲染可编辑 PPTX（免装字体防溢出默认映射：中文字体统一回退至 Microsoft YaHei）
./dist/node/bin.js render examples/meridian-grid-zh/deck-16x9.ts --font-dir examples/meridian-grid-zh/fonts \
  -o examples/meridian-grid-zh/out/deck-16x9.pptx \
  --font-map "Instrument Sans=Calibri" --font-map "Newsreader=Times New Roman" \
  --font-map "Noto Sans CJK SC=Microsoft YaHei" --font-map "Noto Serif CJK SC=Microsoft YaHei"
./dist/node/bin.js render examples/meridian-grid-zh/brief-4x5.ts --font-dir examples/meridian-grid-zh/fonts \
  -o examples/meridian-grid-zh/out/brief-4x5.pptx \
  --font-map "Instrument Sans=Calibri" --font-map "Newsreader=Times New Roman" \
  --font-map "Noto Sans CJK SC=Microsoft YaHei" --font-map "Noto Serif CJK SC=Microsoft YaHei"
./dist/node/bin.js render examples/meridian-grid-zh/tearsheet-letter.ts --font-dir examples/meridian-grid-zh/fonts \
  -o examples/meridian-grid-zh/out/tearsheet-letter.pptx \
  --font-map "Instrument Sans=Calibri" --font-map "Newsreader=Times New Roman" \
  --font-map "Noto Sans CJK SC=Microsoft YaHei" --font-map "Noto Serif CJK SC=Microsoft YaHei"
```

**PPTX 中文衬线体说明：** 如需在 PowerPoint 中保留完整宋体视觉效果并与 PDF 严格一致，建议在本机安装静态版 `Noto Serif CJK SC` 字体并省略 `--font-map "Noto Serif CJK SC=..."` 参数（macOS 也可映射至系统自带的 `Songti SC`）。若未安装该字体，推荐回退至具备原生粗体的 `Microsoft YaHei`；Windows 自带的 `SimSun` 缺少原生粗体且小字号含点阵度量，在紧凑或加粗段落中易略微变宽导致额外换行。
