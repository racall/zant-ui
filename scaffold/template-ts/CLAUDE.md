# __APP_TITLE__

## AI 零猜想速查卡

先读 [DESIGN.md](DESIGN.md) 与 [apple-design-and-animation](.claude/skills/apple-design-and-animation/SKILL.md)。
默认 Apple HIG，`theme.json` 选 `apple` 跟随系统，兼容旧项目可选 `ant`。

- **原生 TSX** 从 `"zant"` 导入 `useTheme, View, Row, Text, Button`，属性先查 `zant.d.ts`。
  不写 `div`、DOM、CSS、`className`、Web 动画库或 JS 事件对象，不把 Skill 的 JS/CSS 导入应用。
- **语义色** 在组件顶层写 `const theme = useTheme();`，例如 `<Text color={theme.colorText}>标题</Text>`。
  辅文用 `colorTextSecondary`，禁用用 `colorTextDisabled`，主操作用 `colorPrimary`，
  状态用 `colorSuccess` / `colorWarning` / `colorError`，分隔用 `colorSplit`。
- **三层材质** 画布 `colorBgBase` → 实色内容 `colorBgContainer` → 浮层 `colorBgElevated`。
  玻璃的背板、边缘、前景分开，正文无折射。当前用实色浮层，禁止虚构滤镜属性。
- **动效** TSX 用 `<View key="panel" motion="slideUp" motionOrigin="top" />` 或 `layoutTransition`。
  Rust 的 `zant::motion::AppleSpring` 预设为 Smooth（默认）、Snappy（切换）、Popover（菜单）、
  Sheet（面板）、Press（回弹）、Interactive（拖动）、Bouncy（少量庆祝）。这些名称不能传给 TSX 的 `motion`。
- **数值滑块** 从 `"zant"` 导入 `Slider`，用 `const [level, setLevel] = useState(40);` 保存数值。
  `<Slider value={level} min={0} max={100} step={5} disabled={false} onChange={setLevel} />`
  直接回传数值。支持小数步长、方向键和 Home / End。
- **内置弹簧** Button 按下缩至 0.98，Switch 和 Segmented 可横拖并按释放速度吸附，
  Slider 跟手，Modal 缩放淡入淡出。无需设置 `motion`，减少动态效果时立即到位。
- **平台** 用 `keyLabel("mod+s")` 显示快捷键，保留系统窗口控件。避免固定窗口坐标。

在项目根目录分别截取两种外观，检查最小窗口、常用窗口及键盘和指针交互。

```sh
ZANT_THEME=light ZANT_SNAPSHOT="$PWD/light.png" ZANT_SNAPSHOT_EXIT=1 zant run --no-hot
ZANT_THEME=dark ZANT_SNAPSHOT="$PWD/dark.png" ZANT_SNAPSHOT_EXIT=1 zant run --no-hot
```

```powershell
$env:ZANT_SNAPSHOT_EXIT = "1"
foreach ($mode in "light", "dark") {
    $env:ZANT_THEME = $mode
    $env:ZANT_SNAPSHOT = Join-Path $PWD "$mode.png"
    zant run --no-hot
}
Remove-Item Env:ZANT_THEME, Env:ZANT_SNAPSHOT, Env:ZANT_SNAPSHOT_EXIT
```

另见 [AGENTS.md](AGENTS.md) 的项目结构和约定。

```bash
zant run              # 默认原地热刷新
zant run --no-hot     # 运行一次；验证 macOS 沙盒
cargo test            # 原生 Rust 测试
```

- 推荐 TSX：`src/App.tsx` 默认导出无 props 根组件，`src/` 只放 `.tsx` / `.ts`，无 JS / DOM / npm。
- Rust 全在 `native/`：`main.rs` 仅 `zant::app!();`，`build.rs` 调 `zant_build::tsx_app()`；
  `<名>.ts` 规范 + `.rs` 实现自动声明 / 注册，参照 `system.*`。生成代码全在 `OUT_DIR`，不手改。
- `app.config.json` 管理标识 `__BUNDLE_ID__`、元数据和窗口；模板 `window.remember: true` 记忆窗口位置 / 尺寸。
- 热刷新保留兼容状态 / 稳定 key 的视图状态；配置等改动重启 `zant run`；`--watch` 是旧重启模式。
  store / Rust 全局变量 / 外部资源不自动恢复，应用负责在卸载前清理资源。
- props 向下、回调向上，最新值用 `setX(prev => …)`，共享状态用 `createStore` / `useStore`；颜色用 `useTheme()`。
  界面检查不同尺寸、浅深主题和各状态；不提交密钥或构建产物。

[TSX 文档](https://github.com/racall/zant-ui/blob/main/docs/tsx.md)。
