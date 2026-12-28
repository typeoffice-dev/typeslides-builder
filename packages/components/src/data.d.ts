/** A value a data file gives: a number, text or a truth value. */
export type DataValue = string | number | boolean;

/** What `cell()` takes: a number format (`"#,##0억"`, `"0.0%"`, `"yyyy-mm-dd"`) and what a number is divided by before it is formatted. */
export interface CellOptions {
  format?: string;
  divide?: number;
}

/** A chart's data as the chart components take it, `null` for an empty cell: spread it into the chart (`<BarChart {...sales.table("실적!A1:D5")} />`). */
export interface ChartData {
  categories: (string | number)[];
  series: { name: string; values: (number | null)[] }[];
}

/** One row of `rows()`: its key (the `key` column's value, or the sheet row number) and its cells by column name. */
export interface DataRow {
  readonly key: DataValue;
  /** The cell of `column` as text, written by `format` when one is given. */
  text(column: string, options?: { format?: string }): string;
  /** The cell of `column` as `cell()` gives it. */
  value(column: string): DataValue;
}

/** A data file of the deck folder. */
export interface DataFile {
  /** One cell (`"실적!B3"`, `"'분기 실적'!B3"`, `"B3"`, a defined name), or a JSON path (`"items[2].name"`): text when `format` is given, else the value; a date cell is `YYYY-MM-DD` without a format. */
  cell(reference: string, options?: CellOptions): DataValue;
  /** A range as a chart's categories and series. `header`: `"row"` (the first row names the series, the default), `"column"` or `"none"`. */
  table(range: string, options?: { header?: "row" | "column" | "none" }): ChartData;
  /** The rows of a range after its header row, each keyed by the `key` column. */
  rows(range: string, options?: { key?: string }): DataRow[];
}

/**
 * A data file of the deck folder (CSV, TSV, an .xlsx or .xlsm workbook, JSON), declared once
 * as a top-level `const` and read by its methods with literal arguments. A CSV without a BOM
 * is UTF-8 unless `encoding` names its encoding (`"euc-kr"`, `"shift_jis"`, `"gb18030"`).
 */
export declare function data(path: string, options?: { encoding?: string }): DataFile;
