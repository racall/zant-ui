# 图表：折线 / 面积（`LineChart`）、仪表（`Gauge`）

由渲染器用 Skia 绘制矢量路径，macOS 与 Windows 像素一致；概念对应 ECharts 的
折线系列（`smooth`、`areaStyle`）和仪表盘（`startAngle`、分段）。

```tsx
<LineChart values={history} width={280} height={48} length={40} max={100}
  glow={3} dot={true} gridColumns={14} gridRows={3} />

<Gauge percent={cpu} size={64} thickness={4} startAngle={225} sweep={270} glow={3}>
  <Text family="mono">{`${Math.round(cpu)}`}</Text>
</Gauge>
```

## LineChart

| 属性 | 默认值 / 说明 |
|---|---|
| `values` | `number[]`，从旧到新 |
| `width`、`height` | 160、48 |
| `length` | 宽度容纳的点数（0：等于 `values` 长度）；数据较少时从右侧开始，像正在填充的历史 |
| `min`、`max` | 底部 0；顶部默认取最大值（至少 `min + 1`） |
| `color` | 线色，默认主题 `colorPrimary` |
| `lineWidth` | 1.5 |
| `smooth` | true：单调三次插值，不会冲出数据范围（不会低于 0） |
| `area`、`areaOpacity` | true、0.35：线下沿着曲线逐层变淡的面积 |
| `glow` | 0；>0 时线和末端点外有该半径的柔光 |
| `invert` | 从顶部向下生长（镜像的第二组数据，如上传在下载下方） |
| `dot` | 最新值处画点 |
| `dotGlow` | 0；>0 时只给最新值的点加该半径的柔光（与整条线的 `glow` 分开；0 时沿用 `glow`） |
| `gridColumns`、`gridRows`、`gridColor` | 背景点阵网格（0：无），颜色默认 `colorBorder` |

## Gauge

| 属性 | 默认值 / 说明 |
|---|---|
| `percent` | 0–100 |
| `size`、`thickness` | 64、6 |
| `color`、`trackColor` | 默认 `colorPrimary`、`colorFillSecondary` |
| `startAngle`、`sweep` | 0、360：从 12 点方向顺时针的起始角和跨度（如 225 / 270 是开口向下的仪表） |
| `segments`、`segmentGap` | 0、3：分成若干段（段到一半才点亮），段间留空角度 |
| `glow` | 0；>0 时已填充部分有柔光 |
| 子元素 | 居中显示在环内 |

`percent = 100`、`trackColor` 透明、`sweep = 90` 的细 `Gauge` 可画沿圆角走的弧形角标。

## 性能

每次重建都会重新生成路径：数据每秒更新一次时直接传新值即可，不需要逐帧补间；
需要过渡时只对少量数值插值（如 `Gauge` 的 `percent`），过渡结束后停止唤醒。
每条路径最多绘制 4096 个点。

Rust：`ui::line_chart(ui::LineChartOptions { .. })`、`ui::gauge(ui::GaugeOptions { .. })`。
