# Schema instances

`generate.py` writes XML instances of the ECMA-376 schemas and of the extension namespaces the Open
XML SDK describes, for every part root the model types, from the schemas alone. `testing/roundtrip`'s `instances` binary reads each instance into the model and
writes it back. An instance is valid against the schemas, so the model must type every element and
value in it: a missing required value, a rejected value, an opaque fragment or any difference between
the instance and what the model writes is a row the model reads wrongly.

The schemas are TypeCORE's `testing/schemas`, in the checkout the workspace builds with
(`testing/typecore_checkout.py` prints it). The generator first checks the schema files against the
SHA-256 values in their `README.md` (`verify.py` beside it) and stops on a mismatch. The ECMA-376
schema files walked are the ones `scripts/model-gen.json` names.

```bash
python3 -m pip install lxml   # once
schemas="$(python3 testing/typecore_checkout.py)/testing/schemas"
python3 testing/schema-instances/generate.py "$schemas/ecma-376" "$schemas/open-xml-sdk" target/instances
cargo run --release --manifest-path testing/roundtrip/Cargo.toml --bin instances -- target/instances --rows testing/coverage/read-write.json
```

`test_values.py` checks the values drawn where a schema takes more than the model reads:
`python3 -m unittest discover -s testing/schema-instances -p 'test_*.py'`.

## Generation

- Instances start at each part root in an ECMA-376 namespace, at each part root the SDK part
  descriptions put in an extension namespace (`cs:chartStyle`, `cs:colorStyle`, `cx:chartSpace`,
  `dsp:drawing`, `p188:authorLst`, `p188:cmLst`), and at `m:oMathPara`, which a presentation holds
  only inside `a14:m`.
- Each instance writes a complex type in full the first time it meets it: every attribute, every
  optional child, every option of a choice that repeats without bound. Later occurrences in the same
  instance hold only what the type requires, so an instance grows with the schema and not with its
  nesting.
- A choice that does not repeat takes its options in turn across instances, per parent type, and
  every enumeration takes its tokens in turn.
- An attribute that names a shape (`Registry::shape_references` of
  `typeslides-registry`: the shared `SHAPE_REFERENCES` and the presentation's rows) holds a shape number even where its type takes
  text (`p:oleObj@spid` is an `a:ST_ShapeID` token): the model reads a reference that is not a
  number as a shape's key.
- `a:graphicData` holds the global elements a graphic frame shows (`a:tbl`, `pic:pic`, `c:chart`,
  `dgm:relIds`, `lc:lockedCanvas`, `p:oleObj` and the diagram headers), so their types are read in
  place.
- `shared-math.xsd` leaves run properties to the host document. A presentation writes `a:rPr` there,
  and WordprocessingML's run and paragraph content has no presentation form.
- Generation for a root ends when every attribute, child, choice option and enumeration token
  reachable from it has appeared. Every instance is validated against the schemas before it is
  written.
- A preset geometry's `a:avLst` that holds guides states every adjust value its preset takes, by
  the standard's names and in its order, each with the formula the first generated guide holds,
  and is left empty for a preset that takes none. The names come from
  TypeCORE's `testing/schemas/ecma-376-geometries/presetShapeDefinitions.xml` with the presets
  its `scripts/geometry-errata.xml` supplies. PowerPoint asks to repair any other list
  (`testing/powerpoint-probes/adjust-values`) and model validation refuses it, so `components`
  could not build the instance otherwise.

## Extension namespaces

The extension namespaces publish no XSD. `sdk_xsd.py` writes one per namespace from the SDK
descriptions in TypeCORE's `testing/schemas/open-xml-sdk` and the supplementary descriptions in
its `testing/schemas/ms-pptx` (`p159`), read the way TypeCORE's `tools/model-gen/gen.py` reads them,
and the generator walks those schemas with the code that walks the ECMA-376 XSDs, so an extension
element follows the same rules: every attribute, child, choice option and enumeration token once,
later occurrences minimal. A run of ECMA-376 elements in a description is the XSD group with the same
elements, and an extension element inside another extension namespace's type is declared in a group
of its own namespace. An attribute whose validators carry a `UnionId` is the union of the
enumerations, numbers and strings they name, each with the bounds or pattern its validator states
(`dsp:CT_Shape@modelId` is an integer or a GUID). A list attribute's number validator bounds each
item (`p14:CT_SectionOld@slideIdLst` from 256). An element whose text the SDK validates as a type it
defines nowhere (`cx:ST_AxisId`, `ask:ST_LineSketchSeed`) takes the base `SDK_ONLY_TYPES` in
TypeCORE's `tools/model-gen/facets.py` gives it, the table model validation reads; a new such type is reported
as not described. An `Any` in a description is left empty.

`hosts.py` says where an instance carries each extension element:

- In an extension list, one `ext` per element, where the SDK names the element among the children
  of that host's `ext` (`a:blip`'s `a14:imgProps`, `p:presentation`'s `p14:sectionLst`), or, where
  it names no host, where the corpus decks show it (`a16:rowId` in `a:tr`). The `ext`
  carries the URI `extension_uris.json` records for the element and host from the corpus decks; the
  SDK descriptions carry no URIs, and an element no deck shows is written under a
  `urn:typeslides:unconfirmed:` URI. The model keeps the URI as a string, so the round trip does
  not depend on it.
- In `mc:AlternateContent`, where the SDK lists the element among an ECMA-376 type's own children
  (`p14:vortex` in `p:transition`, `a14:m` in `a:p`, `c14:style` in `c:chartSpace`). The element is
  an option of the choice holding its ECMA-376 siblings, or the alternative to its one sibling, and
  stands in an `mc:Choice` that requires its namespace. Where the schema requires an ECMA-376 option there,
  an `mc:Fallback` holds the least one with only what its types require; the model keeps it as
  read, so it is not counted as coverage and its values are not rewritten in the `.expected` copy.
- In `a:graphicData`: `cx:chart`, as the corpus decks hold it, and the graphic frames of
  `am3d:model3d`, `com14:compatSp`, `sle:slicer` and `tsle:timeslicer`, which no corpus deck holds
  (`GRAPHIC_DATA`).
- In the extension list of `p:sp`, whose `ext` the SDK describes as any content: every element no
  SDK description places (`p16:designElem`, `p1710:readonlyRecommended`, `p232:phTypeExt` and the
  like), and in the extension list of `c:marker` every such element of a chart extension namespace.
  Every type of a name is placed, each in its own `ext`: `c16:filteredLitCache` is three types. An
  XSD declares a name once, so each of those types is declared locally in a holder (a complex type
  and a global element named `<name>.<type>`); the instance builds the element from that
  declaration and validates it inside its holder, since the `ext` holding it takes any content. The
  child list the SDK keeps for `a:graphicData` names every element it knows and is not read as a
  placement.
- Nowhere on their own: the revision command namespaces `oac`, `pc` and `pc2` and the roaming
  settings namespace `pRoam`, which stand only in parts the model does not type (an instance shows
  the moniker lists a `p188` comment holds), and `aink`, whose enumerations type only InkML
  (`NO_INSTANCE`).

An instance is validated after markup compatibility: each `mc:AlternateContent` is replaced by its
`mc:Fallback`, and each element of an `mc:Choice` is validated on its own.

Beside each instance the generator writes a `.expected` copy holding every value in the form the
model writes it back: the integer form PowerPoint writes, in the unit of the simple type the value is
declared with. A percent string is in thousandths of a percent, except in the chart types that count
whole percents (`c:ST_GapAmount` and its kind); a universal measure is in EMU, except in
`a:ST_TextPoint`, which counts hundredths of a point; `true` is `1` in a type whose members are all
boolean. A value declared in an extension namespace is written back as read, except a boolean, since
the model gives extension values no unit. `instances` compares the written XML with this copy without mapping any value, so a value
the model converts in the wrong unit is a difference.

The run fails when a reachable row was not covered, an in-scope complex type was not reached, or an
extension namespace with rows in `testing/coverage/rows.json` has none that an instance shows. The
types no instance reaches are listed in `UNREACHED` and `EXTENSION_UNREACHED` with the reason. The
run ends with the rows of `rows.json` the instances show, per namespace.

`instances` fails when an ECMA-376 part root of `typeslides_pptx::ROOT_ELEMENTS` has no instance,
so the generator's root list cannot fall behind the model's.

## Per-row record

`--rows <out.json>` writes `[owner, xml, kind, read, write]` for every schema row an instance holds.
The row is named by the model's binding tables: the instance is walked from its root's binding and
each attribute, child and token is resolved to the field that declares it in the owning type, so a
row is a declaration and two types that share a local name stay two rows. A child several variants
of a choice name alike is resolved to the first whose type declares every child element it holds,
as the model's reader picks it. A row is read when every
occurrence is present at the same place in the written XML and the owning type reports none of it as
undeclared, rejected or opaque; it is written when it is read and no difference between the
`.expected` copy and the written XML lands on it. A child mismatch stops the comparison of that
element, so every later child of it counts as not written. A value a union or list simple type holds
is read into a string field, so the tokens of its member types are held by no typed field and get no
record. The run fails when a held row is not read or not written, or when an instance holds a name no
binding of its owning type declares.

`testing/coverage/read-write.json` is the committed record; CI regenerates it, compares it with
`cmp`, and `testing/coverage/join.py` joins it into the read and write columns of `coverage.md`.
