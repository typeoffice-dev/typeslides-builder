// Which plan has which feature: the title over the table, the table across the body.
import { Box, DataTable, Title } from "@typeslides/components";
import type { TableFeatureContract } from "@typeslides/library";

export default function Grid({ title, table, columns }: TableFeatureContract) {
  return (
    <>
      <Title>{title}</Title>
      <Box area={{ placeholder: { type: "body", idx: 1 } }} flexDirection="column">
        <DataTable rows={table} columns={columns} descr={String(title)} />
      </Box>
    </>
  );
}
