// Each criterion rated: the title over the table, the table across the body.
import { Box, DataTable, Title } from "@typeslides/components";
import type { TableRatingContract } from "@typeslides/library";

export default function Grid({ title, table, columns }: TableRatingContract) {
  return (
    <>
      <Title>{title}</Title>
      <Box area={{ placeholder: { type: "body", idx: 1 } }} flexDirection="column">
        <DataTable rows={table} columns={columns} descr={String(title)} />
      </Box>
    </>
  );
}
