# 主题（`theme.json`）

应用根目录的 `theme.json` 定义设计 token，和 `app.config.json`（应用标识、窗口、打包）分开；
改动后 `zant run` 热刷新。没有这个文件时跟随系统浅色 / 深色，使用内置 `antLight` / `antDark`。

```json
{
  "mode": "dark",
  "dark": {
    "colorPrimary": "#5ce1ff",
    "colorBgBase": "#05080d",
    "colorFill": "#5ce1ff33",
    "borderRadius": 4
  },
  "light": { "colorPrimary": "#0a84ff" }
}
```

| 键 | 说明 |
|---|---|
| `mode` | `light` / `dark` 固定主题；`system`（默认）跟随系统，切换外观时自动重建 |
| `light` / `dark` | 该模式下覆盖的 token，名字与 `useTheme()` 返回的字段一致（`colorPrimary`、`colorText`、`borderRadius`、`controlHeight`、`motionDurationMid`…），未写的保持内置值 |
| `$comment` | 备注，构建忽略 |

- 颜色写 `#rgb`、`#rrggbb` 或 `#rrggbbaa`（透明度在最后，和 TSX 颜色一致）；尺寸写数字；动效时长写整数毫秒。
- 未知 token、类型不对、`mode` 拼错时构建报错并指出文件和键。
- 所有内置组件和 `useTheme()` 都使用覆盖后的值；`ZANT_THEME=light|dark` 仍可临时固定模式（同样套用覆盖）。
- `zant run` / `compile` / `package` 会自动识别新建的 `theme.json`；不经 `zant` 直接用 `cargo build` 时，新建后需 `touch app.config.json` 让构建脚本重新运行（之后的修改 Cargo 会自己跟踪）。

Rust 应用：`zant::tsx::app::Config { theme: zant::tsx::app::AppTheme { mode, light, dark }, .. }`，
`light` / `dark` 是 `fn(&mut zant::theme::Theme)`。
