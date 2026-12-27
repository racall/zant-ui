# UI/UX 设计指导原则

Zant UI 面向 Codex、Claude Code 等编程助手。新界面默认遵循 [Apple HIG](https://developer.apple.com/design/human-interface-guidelines/)
与仓库内的 [apple-design-and-animation](.agents/skills/apple-design-and-animation/SKILL.md)
（[Claude Code 副本](.claude/skills/apple-design-and-animation/SKILL.md)）。先读规范与对应参考资料，再用 Zant 原生 API 实现。
通用 Skill 的 Web 示例用于核对数值与行为。TSX 编译到 Rust，无浏览器运行时。Ant Design 5 主题保留给兼容项目。

## 1. 清晰的信息架构

- 确保用户始终知道：**我在哪、能做什么、接下来去哪**。
- 突出核心功能，减少非必要元素与操作步骤。
- 遵循渐进式披露：优先展示重要内容，按需呈现高级功能。
- 不要为了极简而隐藏必要功能。

## 2. 简洁直观的导航

- 优先遵循目标平台的原生设计规范。
- 导航层级清晰、入口明确，避免重复和过度嵌套。
- 使用易理解的图标与标签，保证操作的可发现性。
- 根据当前上下文提供相关操作，而不是堆砌工具栏。

## 3. 精致克制的视觉设计

- 追求**极简、优雅、现代、精致**，而不是空洞或简陋。
- 通过字体、间距、对齐、留白与对比度建立视觉层级。
- 保持统一的色彩、排版、圆角、间距和组件风格。
- 优先使用语义化颜色与系统字体，适配深浅色模式。
- 避免滥用卡片、边框、阴影、渐变和装饰元素。

### Apple 主题的落地规则

- 新项目的 `theme.json` 使用 `"preset": "apple"` 并跟随系统。既有项目省略 preset 或指定 `ant` 保留原外观。
- 每屏至多一个实心主操作、三档字号。紧邻元素间距 8，组内 12–16，区块间 24–32。
  小控件、常规控件和容器的主题圆角分别为 6、10、14。内圆角取外圆角减内距，最低为 0。
- 区分画布、内容、浮层。画布用 `colorBgBase`，卡片与编辑区用 `colorBgContainer`，
  菜单与浮动导航用 `colorBgElevated`。正文保持稳定，不叠折射或高光。
- 常驻玻璃仅考虑背景丰富的主浮动控件。按背板、边缘高光、清晰前景分层，文字与图标不参与折射。
  减少透明度或缺少渲染支持时使用实色浮层。Switch、Slider 和 Segmented 仅在抬起期间使用[原生镜片](docs/motion.md#交互玻璃)，静止后恢复实色。

## 4. 自然流畅的交互

- 操作直观、反馈及时，覆盖 Hover、Pressed、Focused、Disabled 等必要状态。
- 动画应细腻、自然、克制，用于表达状态变化和空间关系，而非炫技。
- 支持合理的键盘操作、快捷键和无障碍体验。
- 充分考虑空状态、加载、错误及成功反馈。
- 桌面优先无回弹的 Smooth。连续拖动使用 Interactive，松手后继承速度，减少动态效果时直接到位。
  TSX 用已有的进出场与布局过渡，物理弹簧由 Rust 组件驱动。

- **数值滑块** 从 `"zant"` 导入 `Slider`，用 `const [level, setLevel] = useState(40);` 保存数值。
  `<Slider value={level} min={0} max={100} step={5} disabled={false} onChange={setLevel} />`
  直接回传数值。支持小数步长、方向键和 Home / End。
- **内置弹簧** Button 按下缩至 0.98，Switch 和 Segmented 可横拖并按释放速度吸附，
  Slider 跟手，Modal 缩放淡入淡出。无需设置 `motion`，减少动态效果时立即到位。

## 5. 平台一致性与性能

- 窗口装饰、快捷键、菜单、对话框顺序和字体遵循 macOS / Windows 宿主习惯。
- 统一产品设计语言，但不强求跨平台界面完全相同。
- 优先保证响应速度、布局稳定性和操作流畅度。
- 避免不必要的依赖、复杂组件层级和性能开销。

## 6. 设计与实现要求

- 先理解产品目标、使用场景和现有架构，再进行设计。
- 优先复用和完善现有组件，保持整体一致性。
- 不盲目套用模板，不为了视觉效果牺牲可用性。
- 主动优化不合理的布局、交互与视觉细节。
- 在最小与常用窗口尺寸分别检查浅色和深色，覆盖悬停、按下、禁用、选中、Tab 焦点和减少动态效果。
  保存真实截图，检查截断、重叠和对比度。涉及光学折射时另验棋盘、明暗照片、滚动黑白文字三种背景。

## 核心准则

**Clarity over Decoration** — 清晰优于装饰。

**Usability over Novelty** — 易用优于新奇。

**Consistency over Complexity** — 一致性优于复杂性。

**Native over Forced Uniformity** — 原生体验优于强制统一。

**Performance over Effects** — 性能优于特效。

**Simplicity without Sacrificing Functionality** — 简洁，但不牺牲功能。

最终目标：**用最少的视觉干扰、最清晰的信息结构和最自然的交互，打造精致、高效、令人愉悦的产品体验。**
