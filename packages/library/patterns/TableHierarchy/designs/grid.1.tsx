// Each row indented by its level, a setting: the title over the table, the table across the body.
import { Box, DataTable, Title } from "@typeslides/components";
import type { TableHierarchyContract } from "@typeslides/library";

export default function Grid({ title, table, columns, levels = [] }: TableHierarchyContract) {
  const cells: { [cell: `r${number}c${number}`]: { tcPr: { marL: `${number}in` } } } = {};
  levels.forEach((level, i) => {
    if (level > 0) {
      cells[`r${i + 1}c1`] = { tcPr: { marL: `${level * 0.5}in` } };
    }
  });
  return (
    <>
      <Title>{title}</Title>
      <Box area={{ placeholder: { type: "body", idx: 1 } }} flexDirection="column">
        <DataTable rows={table} columns={columns} cells={cells} descr={String(title)} />
      </Box>
    </>
  );
}
