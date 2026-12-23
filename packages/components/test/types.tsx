// What the generated declarations accept and refuse. Each `@ts-expect-error` line must
// meet an error, so `tsc` fails when a declaration stops refusing what it should.
/// <reference path="../../../testing/decks/quarterly/.typeslides/deck.d.ts" />
import { Appear, Animate, BarChart, Connector, DataTable, Fade, Group, OleObject, P, Picture, Placeholder, R, Shape, Slide, TextBox, Title, data } from "@typeslides/components";
import { Shape as FileShape } from "@typeslides/components/primitives/shape";
import { TextCharacterProperties } from "@typeslides/components/primitives/text";
import { PresetTransition } from "@typeslides/components/primitives/timing";
import { LegacyComment } from "@typeslides/components/preserved";
import type { ConnectionProps } from "@typeslides/components/primitives/drawing";

// A connection names its shape by key or by id.
export const ends: ConnectionProps[] = [{ id: "card", idx: 0 }, { id: 2, idx: 1 }];

const frame = { x: "1cm", y: "1cm", width: "4cm", height: "2cm" } as const;

export const accepted = (
  <Slide layout="title-content">
    <Title>제목</Title>
    <Shape frame={frame} geometry={{ preset: "upArrow", adjust: { adj1: 50000 } }} line={{ dash: "dash" }} />
    <Shape frame={frame} line={{ width: "2pt", color: "#C00000", sketch: "curved" }} />
    <Shape frame={frame} geometry="triangle" line={{ sketch: { style: "scribble", seed: 5 } }} />
    <Picture frame={frame} src="img/logo.png" geometry="roundRect" line={{ sketch: "freehand" }} />
    <FileShape frame={{ x: 360000, y: 360000, width: 1440000, height: 720000 }} />
    <TextBox frame={frame} shape={{ nvSpPr: { cNvPr: { id: 1, name: "", descr: "merged" } } }}>
      <P>
        <R>
          <TextCharacterProperties b />
          12%
        </R>
      </P>
    </TextBox>
    <Shape key="card" frame={frame} morph="card" effects="none" body={{ anchor: "ctr" }} listStyle={{ lvl1pPr: { algn: "ctr" } }} hyperlink="slide:cover" textBox>
      <P>text</P>
    </Shape>
    <Shape frame={frame} geometry={{ paths: [{ width: 100, height: 50, d: "M 0 50 L 50 0 Z" }] }} scene3d={{ camera: { prst: "orthographicFront" }, lightRig: { rig: "threePt", dir: "t" } }} />
    <Picture frame={frame} src="img/logo.png" fillMode={{ tile: { scaleX: "50%", align: "tl" } }} effects={{ softEdge: { rad: "2pt" } }} />
    <Picture frame={frame} src="img/logo.png" corrections={{ sharpness: "-50%", brightness: "20%", contrast: "-40%", saturation: "150%", temperature: 5300 }} />
    <Picture frame={frame} src="media/hdphoto1.wdp" corrections={{ brightness: "40%", picture: "media/image1.png" }} />
    <Group frame={frame} effects="none" morph="group" />
    <Connector frame={frame} from={{ shape: "card", site: 3 }} to={{ shape: "title", site: 1 }} />
    <OleObject frame={frame} src="embeddings/sheet.xlsx" progId="Excel.Sheet.12" preview="img/logo.png" morph="sheet" />
    <LegacyComment author="a" pos={{ x: 10, y: 10 }}>text</LegacyComment>
    <Placeholder type="body" idx={1} items={["a", { text: "b", items: ["c"] }]} />
    <DataTable
      frame={frame}
      columns={["2cm", "2cm"]}
      rows={[["a", { text: "b", props: { tcPr: { anchor: "ctr" } } }], [null, 3]]}
      rowHeights={["1cm", "1cm"]}
      cells={{ r1c2: { tcPr: { marL: "0.1in" } }, r2: { h: "2cm" } }}
    />
    <BarChart frame={frame} categories={["a"]} series={[{ name: "A", values: [1] }]} shape={{ chart: { plotArea: {} } }} />
    <Animate>
      <Appear target="title" />
      <Fade target="card" repeat={2.5} autoReverse rewind accel="20%" decel="30%" speed="150%" />
      <Fade target="card" trigger="title" repeat="untilNextClick" />
    </Animate>
  </Slide>
);

export const refused = (
  <Slide layout="title-content">
    {/* @ts-expect-error a bare number is a length in file units, not in the main entry */}
    <TextBox frame={{ x: 1, y: "1cm", width: "4cm", height: "2cm" }}>text</TextBox>
    {/* @ts-expect-error a font size takes its unit */}
    <R size={24}>text</R>
    {/* @ts-expect-error no such preset */}
    <Shape geometry="roundRectangle" />
    {/* @ts-expect-error upArrow takes adj1 and adj2 */}
    <Shape geometry={{ preset: "upArrow", adjust: { adj3: 1 } }} />
    {/* @ts-expect-error no such line dash */}
    <Shape line={{ dash: "dotted" }} />
    {/* @ts-expect-error no such sketch style */}
    <Shape line={{ sketch: "wobbly" }} />
    {/* @ts-expect-error a sketch's seed is a number */}
    <Shape line={{ sketch: { style: "curved", seed: "5" } }} />
    {/* @ts-expect-error no such pattern */}
    <Shape fill={{ pattern: { preset: "stripes" } }} />
    {/* @ts-expect-error phClr is no color the deck's theme defines */}
    <Shape fill={{ scheme: "phClr" }} />
    {/* @ts-expect-error an effect takes no children */}
    <Appear target="title">text</Appear>
    {/* @ts-expect-error an effect repeats a number of times, until the next click or until the slide ends */}
    <Appear target="title" repeat="forever" />
    {/* @ts-expect-error a speed takes its unit */}
    <Appear target="title" speed={1.5} />
    {/* @ts-expect-error a connector end names its connection site */}
    <Connector from={{ shape: "card" }} />
    {/* @ts-expect-error a correction's percent takes its unit */}
    <Picture src="img/logo.png" corrections={{ brightness: 20 }} />
    {/* @ts-expect-error a colour temperature is a number of kelvin */}
    <Picture src="img/logo.png" corrections={{ temperature: "5300K" }} />
    {/* @ts-expect-error no such correction */}
    <Picture src="img/logo.png" corrections={{ blur: "20%" }} />
    {/* @ts-expect-error a picture fills its frame by stretching or tiling */}
    <Picture src="img/logo.png" fillMode="fit" />
    {/* @ts-expect-error no component takes a CSS class */}
    <Shape className="card" />
    {/* @ts-expect-error no component takes an event handler */}
    <Shape onClick={() => undefined} />
    {/* @ts-expect-error a shape's style is its theme references, not CSS */}
    <Shape style={{ color: "red" }} />
    {/* @ts-expect-error no HTML element is a component */}
    <div />
    {/* @ts-expect-error no SVG element is a component */}
    <svg />
    {/* @ts-expect-error a title fixes its placeholder */}
    <Title placeholder={{ type: "body" }}>text</Title>
    {/* @ts-expect-error a schema prop of the expansion goes in shape, not beside the declared props */}
    <Title spPr={{}}>text</Title>
    <Title shape={{ spPr: {}, nvSpPr: { cNvPr: { descr: "residue" } } }}>text</Title>
    <Title shape={{ nvSpPr: { cNvSpPr: { spLocks: null } } }}>text</Title>
    <BarChart categories={["a"]} series={[{ name: "A", values: [1] }]} shape={{ chart: { legend: null } }} />
    {/* @ts-expect-error a cell residue is keyed by row and column */}
    <DataTable frame={{ x: "1cm", y: "1cm", width: "4cm", height: "2cm" }} columns={["4cm"]} rows={[["a"]]} cells={{ c1: {} }} />
  </Slide>
);

// @ts-expect-error a slide holds no bare text
export const text = <Slide layout="title-content">text</Slide>;

// @ts-expect-error the deck has no layout of this id
export const layout = <Slide layout="nope" />;

// A morph transition states how it matches objects.
export const morph = <Slide layout="title-content" transition={{ spd: "slow", morph: { option: "byWord" } }} />;

// @ts-expect-error no such morph option
export const morphToken = <Slide layout="title-content" transition={{ morph: { option: "byLine" } }} />;

// A preset transition names one of the presets PowerPoint keeps.
export const preset = <Slide layout="title-content" transition={{ prstTrans: { prst: "curtains" } }} />;

// @ts-expect-error PowerPoint saves a preset it does not keep as a fade
export const presetOther = <Slide layout="title-content" transition={{ prstTrans: { prst: "ripple" } }} />;

// In file units the preset is any string, so a deck read from a file type-checks as printed.
export const presetFile = <PresetTransition prst="ripple" />;

// A data file's reads: a cell as a value, a range as a chart's data, rows by column name.
const sales = data("data/sales.xlsx");
const regions = data("data/regions.csv", { encoding: "euc-kr" });

export const read = (
  <Slide layout="title-content">
    <Title>{sales.cell("Sheet1!B3", { format: "#,##0", divide: 1000 })}</Title>
    <BarChart frame={frame} {...sales.table("Sheet1!A1:D5", { header: "row" })} />
    {regions.rows("A1:C5", { key: "Region" }).map((r) => (
      <TextBox key={String(r.key)} frame={frame}>{r.text("Share", { format: "0%" })}</TextBox>
    ))}
  </Slide>
);

// @ts-expect-error A header is "row", "column" or "none".
sales.table("A1:B2", { header: "rows" });
// @ts-expect-error A format is a string.
sales.cell("B3", { format: 0 });
