# 简体中文 A4 红头文件示例 (`f10`)

一页虚构公司内部红头文件（参照 `GB/T 9704-2012` 版心与视觉结构），基于纯核心 `f10` 原语实现。

## 版式亮点

- A4 标准公文版心边距（上 `37mm`、左 `28mm`、右 `26mm`、下 `35mm`，版心宽 `156mm`）
- 份号（`000001`）、紧急程度（`特急`）、大号套红发文机关标志、六角括号发文字号（`星云办发〔2026〕18号`）与带红五星的红色分隔线（`assets/red-star.svg`）
- 居中公文标题、主送部门、首行缩进两字正文（黑体一级标题 + 宋体正文）
- `layer` 叠加纯矢量半透明红色圆形公章（`assets/red-seal.svg`）实现“骑年压月”盖章效果
- 底部粗-细-粗横线版记（抄送、印发机关与印发日期）及居中页码（`— 1 —`）

## 命令

传入系统中的 `Noto Serif CJK SC` 与 `Noto Sans CJK SC` 字体文件即可检查并渲染（`out/` 已被 gitignore）：

```bash
./dist/node/bin.js check examples/red-header-notice-zh/notice-a4.ts \
  --font /usr/share/fonts/noto-cjk/NotoSerifCJK-Regular.ttc \
  --font /usr/share/fonts/noto-cjk/NotoSerifCJK-Bold.ttc \
  --font /usr/share/fonts/noto-cjk/NotoSansCJK-Bold.ttc \
  -f summary

./dist/node/bin.js render examples/red-header-notice-zh/notice-a4.ts \
  --font /usr/share/fonts/noto-cjk/NotoSerifCJK-Regular.ttc \
  --font /usr/share/fonts/noto-cjk/NotoSerifCJK-Bold.ttc \
  --font /usr/share/fonts/noto-cjk/NotoSansCJK-Bold.ttc \
  -o examples/red-header-notice-zh/out/notice-a4.pdf
```
