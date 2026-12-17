# 子午电网系统 (`f10` 自包含中文示例集)

虚构发行人（`NYSE: MGS` / 子午电网系统股份有限公司）的三份简体中文交付物，共享 `data.ts` 单一数据源、本地 `assets/` 图文素材以及 `fonts/` 可变子集化中文字体（SIL OFL 1.1），零系统字体依赖即可复现编译。

## 交付物清单

| 文件                  | 版式                    | 样式构建                      | 说明                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| :-------------------- | :---------------------- | :---------------------------- | :-------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `deck-16x9.ts`        | `16:9` (`960x540pt`)    | 核心 `f10-engine` + 本地辅助  | 20 页投委会演示文稿：全出血封面、可点击目录、深色分隔页、12x6 网格、局部深色卡片、成对附表、全部 17 类图表预设（含 `stackedArea` 规模与 100% 占比、`stackedHorizontalBars` 段内标签与双向堆叠、`pie` / `donut` 极坐标占比与中心指标、深色 4 阶段分部毛利 `sankey`、浅色 5 阶段合并损益至 FCF `sankey`、`groupedTreemap` 损益成本分配与 `treemap` 全球主要电网订单分布、`scatter` / `bubble` 与 XY 叠加标记）与全部 7 类分类叠加标记（含 `categoryLine` 分类轴分隔线）及 4 类 XY 叠加标记、中文矢量 SVG 架构图、披露页 |
| `brief-4x5.ts`        | `4:5` (`540x675pt`)     | 核心 `f10-engine` + 本地辅助  | 8 页竖版执行摘要简报：全出血封面、KPI 与支柱、双紧凑柱图、横向堆叠收入结构与双向利润率拆解、堆叠面积营收规模与 4 阶段分部毛利流向 `sankey`、深色区域电网 `groupedTreemap` 与同业股权市值池 `treemap`、损益瀑布图与浅色足球场估值图、深色情景路径与同业速览                                                                                                                                                                                                                                                            |
| `tearsheet-letter.ts` | US Letter (`612x792pt`) | 核心 `f10-engine`（自建主题） | 4 页编辑风格股票研究简报：自建 `theme()` 混排 `Newsreader` / `Instrument Sans` / `JetBrains Mono` 与 `Noto CJK SC`，涵盖 `timelineBars`、`multiScenarioLines`、`varianceBridge`、全宽 5 阶段 FY26E 损益至 FCF `sankey`、成对 `stackedArea` 营收规模及 100% 结构演变、全宽损益 `groupedTreemap`、区域电网 `groupedTreemap` 与同业市值池 `treemap`                                                                                                                                                                      |

## 字体来源与子集化

`fonts/` 包含 3 个单区域简体中文可变 `.ttf` 子集（源自上游 `notofonts/noto-cjk` `f8d157532fbf` `Variable/TTF`，许可证见 `fonts/OFL-NotoCJK.txt`）：

- `NotoSansCJKsc-VF.ttf` — `Noto Sans CJK SC`（`wght` `100..=900`，默认 `400`）
- `NotoSansMonoCJKsc-VF.ttf` — `Noto Sans Mono CJK SC`（`wght` `400..=700`，默认 `400`）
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

# 渲染可编辑 PPTX
./dist/node/bin.js render examples/meridian-grid-zh/deck-16x9.ts --font-dir examples/meridian-grid-zh/fonts \
  -o examples/meridian-grid-zh/out/deck-16x9.pptx \
  --font-map "Instrument Sans=Calibri" --font-map "Newsreader=Times New Roman" --font-map "JetBrains Mono=Cascadia Mono" \
  --font-map "Noto Sans CJK SC=Microsoft YaHei" --font-map "Noto Serif CJK SC=SimSun" --font-map "Noto Sans Mono CJK SC=Microsoft YaHei"
./dist/node/bin.js render examples/meridian-grid-zh/brief-4x5.ts --font-dir examples/meridian-grid-zh/fonts \
  -o examples/meridian-grid-zh/out/brief-4x5.pptx \
  --font-map "Instrument Sans=Calibri" --font-map "Newsreader=Times New Roman" --font-map "JetBrains Mono=Cascadia Mono" \
  --font-map "Noto Sans CJK SC=Microsoft YaHei" --font-map "Noto Serif CJK SC=SimSun"
./dist/node/bin.js render examples/meridian-grid-zh/tearsheet-letter.ts --font-dir examples/meridian-grid-zh/fonts \
  -o examples/meridian-grid-zh/out/tearsheet-letter.pptx \
  --font-map "Instrument Sans=Calibri" --font-map "Newsreader=Times New Roman" --font-map "JetBrains Mono=Cascadia Mono" \
  --font-map "Noto Sans CJK SC=Microsoft YaHei" --font-map "Noto Serif CJK SC=SimSun" --font-map "Noto Sans Mono CJK SC=Microsoft YaHei"
```
