import {
  useState, useTheme, t, View, Row, Text, Button, Switch, Segmented, Slider,
} from "zant";

export default function App() {
  const title = "__APP_TITLE__";
  const theme = useTheme();
  const [size, setSize] = useState(24);
  const [alignment, setAlignment] = useState(1);
  const [bold, setBold] = useState(false);

  function reset() {
    setSize(24);
    setAlignment(1);
    setBold(false);
  }

  return (
    <View background={theme.colorBgBase} justify="center" alignItems="center"
      padding={{ top: 24 /* titlebar */, right: 24, bottom: 24, left: 24 }}>
      <View width="100%" maxWidth={460} gap={24}>
        <View gap={8}>
          <Text size={24} weight="semibold" maxLines={1}>{title}</Text>
          <Text color={theme.colorTextSecondary}>{t("app.intro")}</Text>
        </View>

        <View background={theme.colorBgContainer} radius={theme.borderRadiusLg}
          padding={24} gap={24}>
          <Row height={96} alignItems="center"
            justify={alignment === 0 ? "start" : alignment === 1 ? "center" : "end"}>
            <Text size={size} weight={bold ? "bold" : "regular"}>{t("app.sample")}</Text>
          </Row>
          <View height={1} background={theme.colorSplit} />
          <Row justify="spaceBetween" alignItems="center">
            <Text>{t("app.alignment")}</Text>
            <Segmented key="alignment" selected={alignment} onChange={setAlignment}
              options={[{ label: t("app.left") }, { label: t("app.center") }, { label: t("app.right") }]} />
          </Row>
          <View gap={8}>
            <Row justify="spaceBetween">
              <Text>{t("app.size")}</Text>
              <Text color={theme.colorTextSecondary}>{size} pt</Text>
            </Row>
            <Slider key="size" min={14} max={36} step={1} value={size} onChange={setSize} />
          </View>
          <Row justify="spaceBetween" alignItems="center">
            <Text>{t("app.bold")}</Text>
            <Switch key="bold" checked={bold} onChange={setBold} />
          </Row>
        </View>

        <Row justify="end">
          <Button variant="primary" onClick={reset}>{t("app.reset")}</Button>
        </Row>
      </View>
    </View>
  );
}
