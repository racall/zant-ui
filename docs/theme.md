# 主题与语义色

`zant create` 在应用根目录写入 `theme.json`。新项目以 Apple HIG 和
[apple-design-and-animation](../.agents/skills/apple-design-and-animation/SKILL.md) 为设计基准，默认跟随系统。

```json
{
  "preset": "apple",
  "mode": "system"
}
```

既有项目省略文件或 `preset` 时保留 Ant Design 5。Rust 的 `Theme::default()` 仍返回
`zant::theme::tokens::ant_light()`，深色兼容入口为 `ant_dark()`。

## 选取与覆盖

| 键 | 说明 |
|---|---|
| `preset` | `apple` / `ant` 各含浅深两套。也可用 `appleLight`、`appleDark`、`antLight`、`antDark` 预选模式 |
| `mode` | `system` 跟随系统，`light` / `dark` 固定模式。显式指定时优先于预设后缀 |
| `light` / `dark` | 按当前模式覆盖 `useTheme()` 的同名字段，未写的保留预设值 |
| `$comment` | 备注，构建时忽略 |

例如只调整深色的主色和普通圆角，保留其他字段。

```json
{
  "preset": "apple",
  "dark": { "colorPrimary": "#409cff", "borderRadius": 8 }
}
```

- 颜色写 `#rgb`、`#rrggbb` 或 `#rrggbbaa`，透明度在最后。尺寸写数字，时长写整数毫秒。
- 预设、模式、字段或类型错误会在构建时报错。覆盖单个字段不会重新推导悬停色或按下色。
- `zant run` 热刷新该文件。`zant compile` / `zant package` 也识别新增文件。绕过 CLI 新建文件时需触发构建脚本重新运行。
- TSX 截图用 `ZANT_THEME=light|dark` 临时覆盖模式，仍保留预设和对应模式的覆盖值。
  Rust 示例 `zant-components` 单独使用 `ZANT_DARK=1`。

## Apple 预设

在 TSX 组件顶层调用 `const theme = useTheme();`，用 `theme.colorBgBase` 等字段。
画布、实色内容、浮层三个角色分离，只有浮动控制层考虑光学材质。当前原生浮层使用实色。

| TSX 字段 | 浅色 | 深色 |
|---|---|---|
| `colorPrimary` | #007AFF | #0A84FF |
| `colorBgBase` / `colorBgLayout` | #F5F5F7 | #1C1C1E |
| `colorBgContainer` / `colorBgElevated` | #FFFFFF | #2C2C2E |
| `colorText` / `colorTextSecondary` / `colorTextDisabled` | 黑 88% / 60% / 30% | 白 92% / 60% / 30% |
| `colorBorder` / `colorBorderSecondary` / `colorSplit` | 黑 8% | 白 10% |
| `colorSuccess` | #34C759 | #30D158 |
| `colorWarning` | #FF9500 | #FF9F0A |
| `colorError` | #FF3B30 | #FF453A |
| `borderRadiusSm` / `borderRadius` / `borderRadiusLg` | 6 / 10 / 14 | 6 / 10 / 14 |

Rust 的 `apple::labels(&theme)` 提供四级文字，第四级 `quaternary` 为黑 / 白 18%，只用于弱装饰。
`colorTextLight` 保持白色，供实心按钮使用。内圆角用 `concentric_radius`，最小为零。

```rust
use zant::theme::{apple, apple_light, apple_dark, concentric_radius};

let theme = if dark { apple_dark() } else { apple_light() };
let inner = concentric_radius(theme.border_radius_lg, 8.0);
let faint = apple::labels(&theme).quaternary;
```

手写 Rust 可从 `ui::App::theme` 返回所选主题。TSX 构建器生成 `zant::tsx::app::AppTheme`，
通过 `light` / `dark` 两个 `fn(&mut Theme)` 回调先装入预设，再应用覆盖。
