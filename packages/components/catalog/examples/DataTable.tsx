// DataTable: text cells by rows, one merged across two columns.
import { DataTable, Slide, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>DataTable</Title>
      <DataTable descr="Sales by region"
        key="table"
        frame={{ x: "2cm", y: "4.5cm", width: "18cm", height: "4cm" }}
        columns={["6cm", "6cm", "6cm"]}
        rows={[
          ["Region", { text: "First half", colSpan: 2 }],
          ["Home", "12", "15"],
          ["Abroad", "8", "9"],
        ]}
      />
    </Slide>
  );
}
