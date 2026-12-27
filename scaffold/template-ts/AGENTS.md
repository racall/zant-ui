# __APP_TITLE__

## AI 零猜想速查卡

先读 [DESIGN.md](DESIGN.md) 与 [apple-design-and-animation](.agents/skills/apple-design-and-animation/SKILL.md)。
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

## 项目

```tsx
import { useState, Button } from "zant";

export default function App() {
  const [count, setCount] = useState(0);
  return <Button onClick={() => setCount(prev => prev + 1)}>次数：{count}</Button>;
}
```

- `src/App.tsx` 默认导出无 props 的根组件；推荐 TSX，编译成 Rust，无 JS / DOM / npm。
- 应用标识 `__BUNDLE_ID__`；元数据、窗口、`window.remember` 在 `app.config.json`。
  模板启用窗口位置 / 尺寸记忆；删除此字段则默认关闭。macOS 自动提供标准菜单栏。

## 目录

| 路径 | 用途 |
| --- | --- |
| `src/` | 只放 `.tsx` / `.ts`；组件、store、窗口分别在 `components/`、`stores/`、`windows/` |
| `native/main.rs` / `native/build.rs` | 分别为 `zant::app!();` / `fn main() { zant_build::tsx_app(); }` |
| `native/system.ts` / `system.rs` | 原生接口规范 / Rust 实现；TSX `import { info } from "native/system"` |
| `Cargo.toml` | `build = "native/build.rs"`、`[[bin]] path = "native/main.rs"`；框架路径依赖由 CLI 写入 |
| `rust-toolchain.toml` | 创建时继承框架固定工具链 |
| `assets/icons/` | PNG 图标；TSX 用资源 import |
| `zant.d.ts` / `tsconfig.json` | 编辑器类型与补全 |

- 所有 Rust 放 `native/`；顶层 `.rs`（排除 `main` / `build`）自动声明，有同名 `.ts` 才注册；子目录用普通 `mod`。
  新模块实现参照 `native/system.rs`，接口类型由生成 trait 检查。
- 构建器生成 `$OUT_DIR/zant_app.rs`（配置 / 规范 / 注册 / 模块）、`zant_main.rs`（普通入口）、
  `zant_hot.rs`（隐藏库 `zant::hot_app!()` 的入口）；不手改生成代码，不写回 `src/`。

## 约定与命令

```bash
zant run              # 原地热刷新
zant run --no-hot     # 运行一次；验证 macOS 沙盒用此模式
cargo test            # 原生 Rust 测试
```

- `zant run --watch` 为旧重启模式，内存状态重建；`zant compile` 只编译，`zant sync` 同步本平台配置，
  `zant package` 生成本机测试包，`zant build` 发布（`build.config.json`）。
- `src/` TSX / TS、`native/` RS / TS、导入资源原地刷新；配置 / Cargo / 图标 / `native/build.rs` 等重启 `zant run`。
  兼容状态与稳定 key 的视图状态保留；store / Rust 全局变量 / 外部资源不自动恢复，卸载前清理线程与资源。
- 状态单一来源：props 向下、回调向上，最新值用函数式 setter；跨组件 / 窗口用 `createStore` / `useStore`。
  hooks 放组件顶层；UI 只在主线程修改，阻塞工作在 `native/` 后台线程处理。
- 颜色用 `useTheme()` token，通用组件补进 Zant UI；`View` / `Column` / `Row` / `Clickable` 支持
  `motion` / `motionOrigin` / `layoutTransition`。完成后检查尺寸、浅深主题和交互状态，不提交构建缓存或密钥。
- 调试：`ZANT_INPUT_TRACE=1 zant run` 看输入时序，`ZANT_HOT_TRACE=1 zant run` 看热刷新计时。

[TSX](https://github.com/racall/zant-ui/blob/main/docs/tsx.md) ·
[原生模块](https://github.com/racall/zant-ui/blob/main/docs/tsx-native.md) ·
[脚手架 / 热更新](https://github.com/racall/zant-ui/blob/main/docs/scaffold.md) ·
[发布](https://github.com/racall/zant-ui/blob/main/docs/build.md)
