// The library components as JavaScript wrote them before the registry expanded them,
// kept to compare the expansions against. Library components: functions that resolve
// to registered components only. They
// shorten what a deck writes and add nothing the registered components cannot express.

import { jsx } from "@typeslides/components/jsx-dev-runtime.js";

/** The paragraphs of a text body: text and runs become one paragraph, paragraphs stay. */
function paragraphs(children) {
  const list = (Array.isArray(children) ? children.flat(Infinity) : [children]).filter(
    (c) => c !== null && c !== undefined && c !== false && c !== true,
  );
  if (list.length === 0) {
    return [];
  }
  const isParagraph = (c) => typeof c === "object" && c.$$tc === "element" && c.type === "P";
  if (list.every(isParagraph)) {
    return list;
  }
  if (list.some(isParagraph)) {
    throw new TypeError("a shape holds either paragraphs or text and runs, not both");
  }
  return [jsx("P", { children: list })];
}

function isObject(value) {
  return typeof value === "object" && value !== null && !Array.isArray(value) && value.$$tc !== "element";
}

/** `over` merged into `base`: objects key by key, anything else replaced; `null` deletes. */
function merge(base, over) {
  if (over === undefined) {
    return base;
  }
  if (!isObject(over)) {
    throw new TypeError("shape is an object of the shape's schema props");
  }
  const out = { ...base };
  for (const [key, value] of Object.entries(over)) {
    if (value === null) {
      delete out[key];
    } else if (isObject(value) && isObject(out[key])) {
      out[key] = merge(out[key], value);
    } else {
      out[key] = value;
    }
  }
  return out;
}

/** A shape that fills the placeholder `type` (and `idx`) of its layout. */
export function Placeholder({ type, idx, children, shape, ...rest }) {
  const placeholder = idx === undefined ? { type } : { type, idx };
  // A placeholder cannot be grouped, as PowerPoint marks it.
  const nvSpPr = { cNvSpPr: { spLocks: { noGrp: true } } };
  return jsx("Shape", { ...merge({ placeholder, nvSpPr, ...rest }, shape), children: paragraphs(children) });
}

/** The title placeholder. */
export function Title({ children, ...rest }) {
  return Placeholder({ type: "title", children, ...rest });
}

/** The centred title of a title slide. */
export function CenteredTitle({ children, ...rest }) {
  return Placeholder({ type: "ctrTitle", children, ...rest });
}

/** The subtitle placeholder. */
export function Subtitle({ children, ...rest }) {
  return Placeholder({ type: "subTitle", idx: 1, children, ...rest });
}

/** A text box: a rectangle that holds text, at a frame. */
export function TextBox({ children, shape, ...rest }) {
  const props = { nvSpPr: { cNvSpPr: { txBox: true } }, geometry: "rect", ...rest };
  return jsx("Shape", { ...merge(props, shape), children: paragraphs(children) });
}

// Charts. Each writes its data as a sheet: categories down column A from row 2, each
// series' name in row 1 and its values below it, one column per series. The formulas
// and caches of the chart name those cells, and the registry fills the embedded
// workbook from them.

function column(n) {
  let out = "";
  for (let c = n; c >= 0; c = Math.floor(c / 26) - 1) {
    out = String.fromCharCode(65 + (c % 26)) + out;
  }
  return out;
}

function strRef(f, values) {
  return { strRef: { f, strCache: { ptCount: { val: values.length }, pt: values.map((v, idx) => ({ idx, v: String(v) })) } } };
}

function numRef(f, values) {
  return {
    numRef: {
      f,
      numCache: { formatCode: "General", ptCount: { val: values.length }, pt: values.map((v, idx) => ({ idx, v: String(v) })) },
    },
  };
}

function series({ categories, series }, extra) {
  const last = categories.length + 1;
  return series.map((s, i) => {
    const col = column(i + 1);
    const out = {
      idx: { val: i },
      order: { val: i },
      tx: strRef(`Sheet1!$${col}$1`, [s.name]),
      ...(s.color ? { spPr: { fill: s.color } } : {}),
      ...extra(s, i),
      cat: strRef(`Sheet1!$A$2:$A$${last}`, categories),
      val: numRef(`Sheet1!$${col}$2:$${col}$${last}`, s.values),
    };
    return out;
  });
}

function title(text) {
  return {
    tx: { rich: { bodyPr: true, p: [{ r: [{ t: text }] }] } },
    overlay: { val: false },
  };
}

function chartSpace({ frame, name, descr, title: heading, legend = "r" }, plotArea) {
  return {
    frame,
    ...(name ? { name } : {}),
    ...(descr ? { descr } : {}),
    date1904: { val: false },
    roundedCorners: { val: false },
    chart: {
      ...(heading ? { title: title(heading), autoTitleDeleted: { val: false } } : { autoTitleDeleted: { val: true } }),
      plotArea: { layout: true, ...plotArea },
      ...(legend ? { legend: { legendPos: { val: legend }, overlay: { val: false } } } : {}),
      plotVisOnly: { val: true },
      dispBlanksAs: { val: "gap" },
    },
  };
}

function axes(categoryPosition, valuePosition) {
  return {
    catAx: {
      axId: { val: 1 },
      scaling: { orientation: { val: "minMax" } },
      delete: { val: false },
      axPos: { val: categoryPosition },
      majorTickMark: { val: "out" },
      minorTickMark: { val: "none" },
      tickLblPos: { val: "nextTo" },
      crossAx: { val: 2 },
      crosses: { val: "autoZero" },
      auto: { val: true },
      lblAlgn: { val: "ctr" },
      lblOffset: { val: 100 },
      noMultiLvlLbl: { val: false },
    },
    valAx: {
      axId: { val: 2 },
      scaling: { orientation: { val: "minMax" } },
      delete: { val: false },
      axPos: { val: valuePosition },
      majorGridlines: true,
      numFmt: { formatCode: "General", sourceLinked: true },
      majorTickMark: { val: "out" },
      minorTickMark: { val: "none" },
      tickLblPos: { val: "nextTo" },
      crossAx: { val: 1 },
      crosses: { val: "autoZero" },
      crossBetween: { val: "between" },
    },
  };
}

function dataLabels(on) {
  return on
    ? { dLbls: { showLegendKey: { val: false }, showVal: { val: true }, showCatName: { val: false }, showSerName: { val: false }, showPercent: { val: false }, showBubbleSize: { val: false } } }
    : {};
}

/** A bar or column chart of `series` over `categories`. */
export function BarChart({ categories, series: data, direction = "col", grouping = "clustered", dataLabels: labels = false, ...rest }) {
  const stacked = grouping !== "clustered";
  return jsx("Chart", chartSpace(rest, {
    barChart: {
      barDir: { val: direction },
      grouping: { val: grouping },
      varyColors: { val: false },
      ser: series({ categories, series: data }, () => ({ invertIfNegative: { val: false } })),
      ...dataLabels(labels),
      gapWidth: { val: 150 },
      ...(stacked ? { overlap: { val: 100 } } : {}),
      axId: [{ val: 1 }, { val: 2 }],
    },
    ...axes(direction === "bar" ? "l" : "b", direction === "bar" ? "b" : "l"),
  }));
}

/** A line chart of `series` over `categories`. */
export function LineChart({ categories, series: data, markers = true, smooth = false, dataLabels: labels = false, ...rest }) {
  return jsx("Chart", chartSpace(rest, {
    lineChart: {
      grouping: { val: "standard" },
      varyColors: { val: false },
      ser: series({ categories, series: data }, () => ({
        marker: { symbol: { val: markers ? "circle" : "none" } },
        smooth: { val: smooth },
      })),
      ...dataLabels(labels),
      marker: { val: true },
      axId: [{ val: 1 }, { val: 2 }],
    },
    ...axes("b", "l"),
  }));
}

/** A pie, or a doughnut with `holeSize`, of one series over `categories`. */
export function PieChart({ categories, series: data, doughnut = false, holeSize = 50, dataLabels: labels = true, ...rest }) {
  if (data.length !== 1) {
    throw new TypeError("a pie chart shows one series");
  }
  const ser = series({ categories, series: data }, () => ({}));
  const plot = doughnut
    ? { doughnutChart: { varyColors: { val: true }, ser, ...dataLabels(labels), firstSliceAng: { val: 0 }, holeSize: { val: holeSize } } }
    : { pieChart: { varyColors: { val: true }, ser, ...dataLabels(labels), firstSliceAng: { val: 0 } } };
  return jsx("Chart", chartSpace(rest, plot));
}

// Animations. `Animate` holds a slide's effects in the order they play; each effect is
// one of PowerPoint's presets, written with the time nodes PowerPoint writes for it
// (testing/powerpoint-probes/effects). An effect starts on a click, with the previous
// effect or after it. The registry adds the build list and each effect's build group,
// which depend on the kind of shape the effect targets.

const EFFECT = "effect";
/** `from` → PowerPoint's preset subtype. */
const FROM = { top: 1, right: 2, bottom: 4, left: 8 };
/** `from` → the direction of the wipe filter, as PowerPoint writes it. */
const WIPE = { top: "up", right: "right", bottom: "down", left: "left" };

function effect(preset, { target, start = "onClick", duration, delay = 0, from }) {
  if (typeof target !== "string") {
    throw new TypeError(`an effect names its target shape by key`);
  }
  if (!["onClick", "withPrevious", "afterPrevious"].includes(start)) {
    throw new TypeError(`start is onClick, withPrevious or afterPrevious, not ${start}`);
  }
  if (from !== undefined && !(from in FROM)) {
    throw new TypeError(`from is top, right, bottom or left, not ${from}`);
  }
  return { $$tc: EFFECT, preset, target, start, duration, delay, from };
}

/** The target appears at once. */
export function Appear(props) {
  return effect("appear", props);
}
/** The target fades in. */
export function Fade(props) {
  return effect("fade", props);
}
/** The target flies in from an edge of the slide (`from`, bottom by default). */
export function FlyIn(props) {
  return effect("flyIn", props);
}
/** The target is wiped in from a side (`from`, bottom by default). */
export function Wipe(props) {
  return effect("wipe", props);
}
/** The target grows from its centre. */
export function Zoom(props) {
  return effect("zoom", props);
}
/** The target opens from its vertical centre line. */
export function Split(props) {
  return effect("split", props);
}
/** The target fades in while rising a little. */
export function FloatIn(props) {
  return effect("floatIn", props);
}
/** The target fades out. */
export function FadeOut(props) {
  return effect("fadeOut", props);
}

/** Each preset: its ID, class, subtype, default duration and behaviours. */
const PRESETS = {
  appear: { id: 1, cls: "entr", subtype: () => 0, duration: 0, behaviours: (b) => [b.show()] },
  fade: { id: 10, cls: "entr", subtype: () => 0, duration: 500, behaviours: (b) => [b.show(), b.filter("in", "fade")] },
  flyIn: {
    id: 2,
    cls: "entr",
    subtype: (from) => FROM[from],
    duration: 500,
    behaviours: (b, from) => {
      const x = { left: "0-#ppt_w/2", right: "1+#ppt_w/2" }[from] ?? "#ppt_x";
      const y = { top: "0-#ppt_h/2", bottom: "1+#ppt_h/2" }[from] ?? "#ppt_y";
      return [b.show(), b.move("ppt_x", x, "#ppt_x", true), b.move("ppt_y", y, "#ppt_y", true)];
    },
  },
  wipe: { id: 22, cls: "entr", subtype: (from) => FROM[from], duration: 500, behaviours: (b, from) => [b.show(), b.filter("in", `wipe(${WIPE[from]})`)] },
  zoom: {
    id: 23,
    cls: "entr",
    subtype: () => 16,
    duration: 500,
    behaviours: (b) => [b.show(), b.grow("ppt_w"), b.grow("ppt_h")],
  },
  split: { id: 16, cls: "entr", subtype: () => 21, duration: 500, behaviours: (b) => [b.show(), b.filter("in", "barn(inVertical)")] },
  floatIn: {
    id: 42,
    cls: "entr",
    subtype: () => 0,
    duration: 1000,
    behaviours: (b) => [b.show(), b.filter("in", "fade"), b.move("ppt_x", "#ppt_x", "#ppt_x", false), b.move("ppt_y", "#ppt_y+.1", "#ppt_y", false)],
  },
  fadeOut: { id: 10, cls: "exit", subtype: () => 0, duration: 500, behaviours: (b) => [b.filter("out", "fade"), b.hide()] },
};

/** A slide's effects, played in order, as the slide's timing. */
export function Animate({ children }) {
  const effects = (Array.isArray(children) ? children.flat(Infinity) : [children]).filter(
    (c) => c !== null && c !== undefined && c !== false && c !== true,
  );
  for (const e of effects) {
    if (typeof e !== "object" || e.$$tc !== EFFECT) {
      throw new TypeError("Animate holds effects only");
    }
  }
  if (effects.length === 0) {
    throw new TypeError("Animate holds at least one effect");
  }
  if (effects[0].start !== "onClick") {
    throw new TypeError("the first effect starts on a click");
  }
  // Time nodes are numbered in document order, as PowerPoint numbers them.
  let last = 0;
  const id = () => ++last;
  const root = { id: id(), dur: "indefinite", restart: "never", nodeType: "tmRoot" };
  const main = { id: id(), dur: "indefinite", nodeType: "mainSeq" };
  const clicks = [];
  let click = null;
  let group = null;
  for (const e of effects) {
    const preset = PRESETS[e.preset];
    const from = e.from ?? "bottom";
    const duration = e.duration === undefined ? preset.duration : Math.round(e.duration * 1000);
    const delay = Math.round(e.delay * 1000);
    if (e.start === "onClick") {
      click = { cTn: { id: id(), fill: "hold", stCondLst: { cond: { delay: "indefinite" } }, childTnLst: { par: [] } } };
      clicks.push(click);
      group = null;
    }
    if (e.start !== "withPrevious" || group === null) {
      const at = group === null ? 0 : group.end;
      group = { at, end: at, par: { cTn: { id: id(), fill: "hold", stCondLst: { cond: { delay: at } }, childTnLst: { par: [] } } } };
      click.cTn.childTnLst.par.push(group.par);
    }
    const node = {
      id: id(),
      presetId: preset.id,
      presetClass: preset.cls,
      presetSubtype: preset.subtype(from),
      fill: "hold",
      nodeType: { onClick: "clickEffect", withPrevious: "withEffect", afterPrevious: "afterEffect" }[e.start],
      stCondLst: { cond: { delay } },
    };
    const target = { spTgt: { spid: e.target } };
    const behaviour = {
      show: () => ({ set: visibility(id(), target, "visible", 0) }),
      hide: () => ({ set: visibility(id(), target, "hidden", Math.max(duration - 1, 0)) }),
      filter: (transition, filter) => ({ animEffect: { transition, filter, cBhvr: { cTn: { id: id(), dur: duration }, tgtEl: target } } }),
      move: (attr, start, end, additive) => ({
        anim: {
          calcmode: "lin",
          valueType: "num",
          cBhvr: { ...(additive ? { additive: "base" } : {}), cTn: { id: id(), dur: duration, fill: "hold" }, tgtEl: target, attrNameLst: { attrName: [attr] } },
          tavLst: { tav: [{ tm: 0, val: { strVal: { val: start } } }, { tm: 100000, val: { strVal: { val: end } } }] },
        },
      }),
      grow: (attr) => ({
        anim: {
          calcmode: "lin",
          valueType: "num",
          cBhvr: { cTn: { id: id(), dur: duration, fill: "hold" }, tgtEl: target, attrNameLst: { attrName: [attr] } },
          tavLst: { tav: [{ tm: 0, val: { fltVal: { val: 0 } } }, { tm: 100000, val: { strVal: { val: `#${attr}` } } }] },
        },
      }),
    };
    node.childTnLst = { choice: preset.behaviours(behaviour, from) };
    group.par.cTn.childTnLst.par.push({ cTn: node });
    group.end = Math.max(group.end, group.at + delay + Math.max(duration, 1));
  }
  main.childTnLst = { par: clicks };
  const slideTarget = { sldTgt: true };
  root.childTnLst = {
    seq: {
      concurrent: true,
      nextAc: "seek",
      cTn: main,
      prevCondLst: { cond: { evt: "onPrev", delay: 0, tgtEl: slideTarget } },
      nextCondLst: { cond: { evt: "onNext", delay: 0, tgtEl: slideTarget } },
    },
  };
  return jsx("SlideTiming", { tnLst: { par: { cTn: root } } });
}

/** A behaviour that sets the target's visibility at `delay`. */
function visibility(id, target, value, delay) {
  return {
    cBhvr: { cTn: { id, dur: 1, fill: "hold", stCondLst: { cond: { delay } } }, tgtEl: target, attrNameLst: { attrName: ["style.visibility"] } },
    to: { strVal: { val: value } },
  };
}

// Slide furniture: the date, footer and slide number placeholders, at the idx PowerPoint's
// own layouts give them.

/** The slide number, in the slide number placeholder. */
export function SlideNumber({ children, ...rest }) {
  const field = jsx("Field", { type: "slidenum", children: "‹#›" });
  return Placeholder({ type: "sldNum", idx: 12, ...rest, children: jsx("P", { children: children ?? field }) });
}

/** The date, in the date placeholder: a date field of `format` that PowerPoint keeps
 * current, or the text given. */
export function DateTime({ format = "datetime1", children, ...rest }) {
  const field = jsx("Field", { type: format, children: "" });
  return Placeholder({ type: "dt", idx: 10, ...rest, children: jsx("P", { children: children ?? field }) });
}

/** The footer text, in the footer placeholder. */
export function Footer({ children, ...rest }) {
  return Placeholder({ type: "ftr", idx: 11, ...rest, children });
}

// Lists and tables.

/** Each item and its sub-items as paragraphs, one level deeper per nesting. */
function items(list, level, out) {
  for (const item of list) {
    if (typeof item === "string" || typeof item === "number") {
      out.push({ text: String(item), level });
    } else if (item && typeof item === "object" && typeof item.text === "string") {
      out.push({ text: item.text, level });
      items(item.items ?? [], level + 1, out);
    } else {
      throw new TypeError("an item is a string or { text, items }");
    }
  }
  return out;
}

/** A bulleted list of `items` (strings, or `{ text, items }` for sub-items), in a text
 * box at `frame`, or in the placeholder `placeholder` names. Each level hangs its
 * bullet a quarter inch to the left of its text, as PowerPoint does. */
export function BulletList({ items: list, bullet = { char: "•", font: "Arial" }, ...rest }) {
  if (!Array.isArray(list) || list.length === 0) {
    throw new TypeError("a BulletList has items");
  }
  const children = items(list, 0, []).map(({ text, level }) =>
    jsx("P", {
      level,
      bullet,
      marginLeft: 228600 + level * 457200,
      indent: -228600,
      children: text,
    }),
  );
  if (rest.placeholder) {
    return jsx("Shape", { ...rest, children });
  }
  return TextBox({ ...rest, children });
}

/** PowerPoint's default table style, Medium Style 2 - Accent 1. */
const MEDIUM_STYLE_2_ACCENT_1 = "{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}";

/** A table of `rows` at `frame`: each cell is text, or `{ text, colSpan, rowSpan }` for a
 * merged cell, whose covered cells the table fills in. `columns` gives the column widths;
 * every row is `rowHeight` tall. */
export function DataTable({
  rows,
  columns,
  rowHeight = "1cm",
  header = true,
  banded = true,
  style = MEDIUM_STYLE_2_ACCENT_1,
  frame,
  name,
  descr,
  key,
}) {
  if (!Array.isArray(rows) || rows.length === 0 || !Array.isArray(columns) || columns.length === 0) {
    throw new TypeError("a DataTable has rows and columns");
  }
  const width = columns.length;
  // What each grid cell holds: an origin cell, or the origin that covers it.
  const grid = rows.map(() => new Array(width).fill(null));
  rows.forEach((row, r) => {
    let c = 0;
    for (const cell of row) {
      while (c < width && grid[r][c] !== null) {
        c += 1;
      }
      if (c >= width) {
        throw new TypeError(`row ${r + 1} has more cells than the table has columns`);
      }
      const spec = typeof cell === "object" && cell !== null ? cell : { text: cell };
      const colSpan = spec.colSpan ?? 1;
      const rowSpan = spec.rowSpan ?? 1;
      if (c + colSpan > width || r + rowSpan > rows.length) {
        throw new TypeError(`the cell at row ${r + 1}, column ${c + 1} spans past the table`);
      }
      for (let dr = 0; dr < rowSpan; dr += 1) {
        for (let dc = 0; dc < colSpan; dc += 1) {
          if (grid[r + dr][c + dc] !== null) {
            throw new TypeError(`the cell at row ${r + 1}, column ${c + 1} overlaps another`);
          }
          grid[r + dr][c + dc] = dr === 0 && dc === 0 ? { spec, colSpan, rowSpan } : { hMerge: dc > 0, vMerge: dr > 0 };
        }
      }
      c += colSpan;
    }
  });
  // Row and column IDs as PowerPoint numbers a new table's.
  const tr = grid.map((cells, r) => ({
    h: rowHeight,
    extLst: { ext: { uri: "{0D108BD9-81ED-4DB2-BD59-A6C34878D82A}", rowId: { val: 10000 + r } } },
    tc: cells.map((cell, c) => {
      if (cell === null) {
        throw new TypeError(`row ${r + 1} leaves column ${c + 1} empty`);
      }
      const body = (text) => ({
        bodyPr: true,
        lstStyle: true,
        p: text === "" ? { endParaRPr: { lang: "ko-KR" } } : { r: { t: text } },
      });
      if (cell.spec) {
        return {
          ...(cell.colSpan > 1 ? { gridSpan: cell.colSpan } : {}),
          ...(cell.rowSpan > 1 ? { rowSpan: cell.rowSpan } : {}),
          txBody: body(String(cell.spec.text ?? "")),
          tcPr: true,
        };
      }
      return {
        ...(cell.hMerge ? { hMerge: true } : {}),
        ...(cell.vMerge ? { vMerge: true } : {}),
        txBody: body(""),
        tcPr: true,
      };
    }),
  }));
  const tbl = {
    tblPr: { firstRow: header, bandRow: banded, tableStyleId: style },
    tblGrid: {
      gridCol: columns.map((w, c) => ({
        w,
        extLst: { ext: { uri: "{9D8B030D-6E8A-4147-A177-3AD203B41FA5}", colId: { val: 20000 + c } } },
      })),
    },
    tr,
  };
  return jsx(
    "GraphicFrame",
    {
      frame,
      ...(name ? { name } : {}),
      ...(descr ? { descr } : {}),
      nvGraphicFramePr: { cNvGraphicFramePr: { graphicFrameLocks: { noGrp: true } } },
      graphic: { graphicData: { uri: "http://schemas.openxmlformats.org/drawingml/2006/table", tbl } },
    },
    key,
  );
}
