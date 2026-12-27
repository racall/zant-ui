# 动效

```tsx
import { useState, View, Button, Text } from "zant";

export default function App() {
  const [open, setOpen] = useState(false);
  return <View padding={24} gap={12}>
    <Button onClick={() => setOpen(prev => !prev)}>切换内容</Button>
    {open && <View key="panel" motion="slideUp" motionOrigin="top">
      <Text>内容出现和消失时过渡</Text>
    </View>}
  </View>;
}
```

## 进出场（presence）

| `motion` | 效果 | 进入 / 退出时长 |
|---|---|---|
| `fade` | 透明度 | 200ms |
| `zoomBig` | 0.8→1 缩放与透明度 | 200ms |
| `zoomBigFast` | 同上，用于 Tooltip | 100ms |
| `slideUp` / `slideDown` | 从上 / 下边缘纵向缩放与透明度 | 200ms |
| `moveUp` | 下移 8px 入场与透明度 | 200ms |

`View` / `Column` / `Row` / `Clickable` 都有 `motion`、`motionOrigin`（默认 `center`）与
`layoutTransition`；Rust 是 `BoxOptions` / `ViewOptions` 的同名字段，或 `ui::Style`。
`motionOrigin` 支持 topLeft/top/topRight、left/center/right、bottomLeft/bottom/bottomRight。
节点需有稳定 key；退场时继续绘制，但已退出布局、命中测试与焦点；同 key 再次出现会复活节点。
DropdownMenu、Select 弹层与 Modal 等组件已内置过渡。

## 原生控件的默认弹簧

```tsx
import { useState, Slider } from "zant";

export default function App() {
  const [level, setLevel] = useState(40);
  return <Slider value={level} min={0} max={100} step={5}
    disabled={false} onChange={setLevel} />;
}
```

这些控件无需额外的 TSX 动效属性。系统减少动态效果、截图模式或 `ZANT_NO_MOTION=1` 会让它们直接到位。

| 组件 | 交互与呈现 |
|---|---|
| Button | Press 弹簧让按下状态缩至 0.98，松手回到 1。命中区域不变，系统标题栏按钮保持原尺寸。 |
| Switch、Segmented | 捕获指针，横拖时用 Interactive 跟手，松手按衰减后的速度投影并用 Snappy 吸附。单击仍切换。 |
| Slider | 捕获指针并连续回传变化后的数值，Interactive 只平滑外观。方向键调整一步，Home / End 到两端。 |
| Modal | Popover 同步驱动遮罩淡入淡出与面板 0.94–1 缩放。保留稳定 key，退出中重新打开会继承速度。 |

Slider 默认 `value=0`、`min=0`、`max=100`、`step=1`。步长从 min 起算，支持小数，两端均可达。
非正步长允许连续拖动，方向键调整范围的 1%。`disabled` 禁止交互。`onChange` 收到 number，
Rust 使用 `ui::slider(ui::SliderOptions { on_change: Some(ui::number_action(...)), ..Default::default() })`。

Switch、Segmented 和 Slider 在节点中保留位置与 `lift` 弹簧。按下或移动中抬起，停稳后回落。
按住静止时无需反复请求绘制。业务组件只保存选项或数值。

### 交互玻璃

Switch 抬起时使用外凸内凹的 Lip 边缘，Slider、Segmented 和 Apple Tabs 使用 Convex 边缘。
两种镜片的折射带约占短边的 17%，不加模糊。先画轨道，再画镜片，最后画文字和图标。
`lift <= 0.001` 时直接画常规控件，跳过背板复制、离屏分配和着色器绘制。

Rust 自绘使用 `Canvas::glass(rect, radius, lift, profile, solid)`。返回 `false` 时由调用方
画实色回退。按当前主题绘制可调用 `Canvas::lens(rect, radius, lift, profile, solid, dark)`。
`renderer::canvas::Glass` 提供 `Lip`、`Convex` 和浮层用的 `Frosted`。
材质参数由 `crates/zant/src/renderer/material.rs` 统一定义，两端共用
`skia_bridge.h` 的 `ZantGlassSpec`。五次曲线在肩部两侧保持二阶连续，边缘采样始终限制在本次复制范围内。

Apple 预设下，打开的菜单和模态框是已抬起的浮层。它们先对背板做 14 pt 高斯模糊，
再在 8 pt 边缘带内做全分辨率折射。其余区域复用已处理的背板。Rust 可用
`ui::glass_panel(column)` 和 `ui::sheet(column, ui::SheetState::Presented)` 装饰容器。
菜单、紧凑面板、模态框和大面板的圆角依次为 14、19、24 和 36 pt。
`SheetState::Inline` 保留静态半透明底色，`Disabled` 关闭高光与交互。
`ui::styled` 指定背景色时覆盖材质。键盘焦点轮廓和两层阴影均不占布局空间。

验证时设置 `ZANT_STAGE3_DIR` 和可选的 `ZANT_GLASS_PHOTO` 图片路径，执行
`./scripts/cargo.sh test -p zant --lib --release renderer::material`。
`ZantGlassStats` 记录画布累计的背板分配、玻璃绘制及透明度图层次数；
静止、悬停、键盘焦点和禁用的控件不触发三者。
Skia 在初始化时缓存 SkRuntimeEffect，每个画布按需复用一块背板，按设备像素截取局部区域。
Metal 与 D3D12 使用可采样的交换链纹理，CPU 光栅使用相同的绘制路径。

创建渲染器时读取 macOS 减少透明度、Windows 透明效果与高对比度设置。
`ZANT_REDUCE_TRANSPARENCY=1` 可单独验证实色回退。`ZANT_NO_MOTION=1` 和应用截图模式
也使用实色。透明度动画的临时图层内无法取得完整背景时，同样使用常规控件。

## 布局过渡

```tsx
<View key="thumb" layoutTransition width={wide ? 240 : 120} />
```

`layoutTransition` 用默认的 200ms 过渡；自定义时长或 `anchor` 用 Rust：

```rust
use zant::{motion::motion, ui};

let node = ui::styled(ui::column(ui::BoxOptions {
    key: Some("thumb".into()),
    ..Default::default()
}), ui::Style {
    absolute: Some(true),
    anchor: Some(0),
    layout_transition: Some(motion::Transition {
        duration_ms: 300,
        ..Default::default()
    }),
    ..Default::default()
});
```

叶容器布局位置或尺寸改变时，从旧盒子过渡到新盒子；窗口缩放不触发此过渡。
Tabs 下划线使用此机制。Segmented 用 `anchor` 定位，滑块由弹簧驱动。TSX 没有 `anchor` 属性。

## 组件实现与检查

- 状态是唯一来源；组件 `animate` 用 `Animated::retarget` 计算呈现值，状态变化处 `tree.poke(id)`。
  Runtime 只推进登记的动画节点；动画帧只重绘，不重建，不用应用状态逐帧驱动。
- `Transition` 默认 200ms、`EaseInOut`、无延迟；缓动与 presence 实现在 `crates/zant/src/motion/`。
- 节点 id 会复用，应用不要跨帧保存 `NodeId`。
- `ZANT_NO_MOTION=1`、截图模式或系统“减少动态效果”会关闭动效。
- 测试用 `runtime.clock` 注入假时钟，不 sleep；见 `crates/zant/tests/motion_test.rs`。
  Release 下用 `ZANT_FRAME_STATS=1` 检查耗时，见 [开发与测试](development.md)。

## Apple 物理弹簧（Rust）

连续手势或频繁改目标时使用 `zant::motion::{AppleSpring, Spring}`。
原生参数对齐 [Skill 的 spring.js](../.agents/skills/apple-design-and-animation/assets/spring.js)。
TSX 的 `motion` 仍使用上面的进出场名称。主题切换不会把已有动画自动替换成弹簧。

| AppleSpring | response（秒） | bounce | 用途 |
|---|---:|---:|---|
| Smooth | 0.35 | 0 | 桌面默认、列表、侧栏 |
| Snappy | 0.28 | 0.15 | 开关、分段选中态 |
| Popover | 0.24 | 0.05 | 菜单 |
| Sheet | 0.38 | 0 | 面板、对话框 |
| Press | 0.20 | 0.10 | 按压释放 |
| Interactive | 0.15 | 0 | 拖动跟手 |
| Bouncy | 0.40 | 0.30 | 低频庆祝反馈 |

`parameters()` 返回上表两列数值。阻尼比为 `1 - bounce`，角频率为 `2π / response`。
response 描述响应速度，实际停止时间取决于位移、速度和收敛阈值。

```rust
use zant::motion::{AppleSpring, Spring, project, release_velocity_decay};

let mut x = Spring::new(0.0, AppleSpring::Interactive);
x.retarget(64.0);
x.step(1.0 / 60.0);
let v = release_velocity_decay(420.0, 24.0);
let destination = (x.value() + project(v, 0.99)).clamp(0.0, 120.0);
x.set_preset(AppleSpring::Snappy);
x.retarget_with_velocity(destination, v);
```

- 弹簧保存在组件实例中。`retarget` 保留当前速度，折返时运动连续。`retarget_with_velocity` 接收释放速度（逻辑像素/秒）。
- 在 `animate` 用相邻时间戳之差换算秒数传给 `step(dt)`，在 `paint` 读取 `value()`。
  `step` 返回是否还需下一帧，返回 false 时仍要绘制最终位置。减少动态效果时改目标或推进都会瞬跳并清零速度。
- 每帧最多积分 32 ms，半隐式欧拉子步最长 1/120 秒，先更新速度，再更新位置。
  30 Hz 下每帧略有截断，后台恢复不会追算整段暂停时间。归一化值建议 `with_precision(0.001, 0.02)`。
- `release_velocity_decay(v, elapsed_ms)` 从最后移动后 18 ms 开始衰减，时间常数 28 ms，限速 ±1400。
  `project(v, r)` 返回额外位移，常规用 0.998，快速停止用 0.99。调用方负责范围约束或吸附。
- `rubber_band(overscroll, dim, 0.55)` 返回带方向的阻尼越界量。
  `liquid_stretch(vx, lifted)` 接收横向速度和 0–1 抬起进度，返回双轴缩放、拉伸量、形变状态与强度。
  减少动态效果时缩放均为 1。此函数只计算几何参数，材质绘制仍由渲染器负责。
