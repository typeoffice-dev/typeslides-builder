// TableColumn: each column's width; the table gathers its columns into its grid.
import { GraphicFrame, P, Slide, Table, TableCell, TableColumn, TableRow, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>TableColumn</Title>
      <GraphicFrame key="table" frame={{ x: "2cm", y: "4.5cm", width: "12cm", height: "2cm" }} descr="Sales by region">
        <Table tblPr={{ firstRow: true, bandRow: true }}>
          <TableColumn w="6cm" />
          <TableColumn w="6cm" />
          <TableRow h="1cm">
            <TableCell><P>Region</P></TableCell>
            <TableCell><P>Sales</P></TableCell>
          </TableRow>
          <TableRow h="1cm">
            <TableCell><P>Home</P></TableCell>
            <TableCell tcPr={{ anchor: "ctr" }}><P>12</P></TableCell>
          </TableRow>
        </Table>
      </GraphicFrame>
    </Slide>
  );
}
