//! Charts, graphic frames, diagrams and SmartArt.

use super::*;

impl Builder<'_> {
    /// A chart: its props other than `frame`, `name` and `placeholder` make the chart
    /// part, the cells its references name make the embedded workbook, its chart style,
    /// chart colors, user shapes and theme override children make the parts beside it, and
    /// the graphic frame that shows it takes the rest.
    pub(super) fn chart(&mut self, node: &Node) -> Node {
        let registry = self.registry;
        let index = self.counts().charts;
        let mut space = node.clone();
        space.component = registry.component_name("c:CT_ChartSpace");
        let mut frame_props = BTreeMap::new();
        for k in FRAME_PROPS {
            if let Some(v) = space.props.remove(*k) {
                frame_props.insert(k.to_string(), v);
            }
        }
        // `workbook={false}`: the chart keeps its caches and no workbook is made.
        let make_workbook = !matches!(space.props.remove("workbook"), Some(Prop::Bool(false)));
        let key = format!(
            "chart:{}",
            node.key.clone().unwrap_or_else(|| index.to_string())
        );
        let drawing_ct = <cdr::Drawing as Bound>::binding().ct;
        let drawing_component = registry.component_name(drawing_ct);
        // The package writer names the user shapes drawing's relationship itself.
        if space.props.remove("userShapes").is_some() {
            self.finding(
                Code::ChildNotAllowed,
                node,
                format!("{key}: a chart's user shapes are its {drawing_component} child"),
            );
        }
        let [style, colors, drawing, theme_override] = self.take_part_children(
            &key,
            "a Chart",
            &mut space,
            [
                &registry.component_name(<cs::ChartStyle as Bound>::binding().ct),
                &registry.component_name(<cs::ColorStyle as Bound>::binding().ct),
                &drawing_component,
                "ThemeOverride",
            ],
        );
        let theme_override = theme_override.map(|n| self.theme_override(&n));
        // A non-finite value caches as `0`, as Excel caches an error cell; the workbook cell
        // keeps the error.
        let non_finite: Vec<_> = space
            .props
            .values_mut()
            .flat_map(workbook::zero_non_finite)
            .collect();
        let (mut chart, mut rels) =
            self.part::<c::ChartSpace>("c:CT_ChartSpace", "c:chartSpace", &space, &key);
        let (style, colors) = self.chart_style_parts(&key, style, colors);
        let user_shapes = drawing.map(|n| {
            let (drawing, rels) = self.part::<cdr::Drawing>(drawing_ct, "c:userShapes", &n, &key);
            ChartDrawing { drawing, rels }
        });
        let xml = typecore_ooxml::write_fragment(&chart, "c:chartSpace");
        // A chart that names its workbook file keeps it; otherwise its references' cells
        // make one.
        let workbook = match workbook::sheets(&xml) {
            _ if chart.external_data.is_some() || !make_workbook => None,
            Ok(mut sheets) if !sheets.is_empty() => {
                workbook::mark_non_finite(&mut sheets, &non_finite);
                let id = "rIdW1".to_string();
                chart.external_data = Some(Box::new(c::ExternalData {
                    r_id: Some(id.clone()),
                    auto_update: Some(Box::new(c::Boolean {
                        val: Some(false),
                        ..Default::default()
                    })),
                    ..Default::default()
                }));
                rels.push(Relationship {
                    id,
                    kind: RelKind::Package,
                    target: RelTarget::Workbook,
                });
                Some(Workbook::Cells(sheets))
            }
            Ok(_) => None,
            Err(e) => {
                self.finding(Code::ValueInvalid, node, format!("{key}: {e}"));
                None
            }
        };
        self.charts.push(Held::new(Chart {
            chart,
            rels,
            workbook,
            style,
            colors,
            user_shapes,
            theme_override,
        }));
        let target = object([("rId", Prop::String(format!("chart:{index}")))]);
        self.graphic_frame(node, frame_props, CHART_URI, "c:chart", target)
    }

    /// The graphic frame that shows a part lifted out of `node`: `props` are the frame's
    /// own, and its graphic data holds the `variant` element pointing at `target`.
    pub(super) fn graphic_frame(
        &mut self,
        node: &Node,
        props: BTreeMap<String, Prop>,
        uri: &str,
        variant: &str,
        target: Prop,
    ) -> Node {
        let registry = self.registry;
        let mut frame = Node::new(registry.component_name("p:CT_GraphicalObjectFrame"));
        frame.key = node.key.clone();
        frame.source = node.source.clone();
        // A frame written in full (`graphicFrame`, as an imported deck writes it) is the
        // base the convenience props add to.
        let mut props = props;
        if let Some(base) = props.remove("graphicFrame") {
            match base {
                Prop::Object(base) => {
                    for (k, v) in base {
                        props.entry(k).or_insert(v);
                    }
                }
                _ => self.finding(
                    Code::ValueInvalid,
                    node,
                    "graphicFrame is the frame's props".into(),
                ),
            }
        }
        frame.props = props;
        match registry
            .type_of("a:CT_GraphicalObjectData")
            .and_then(|t| variant_prop(&t, variant))
        {
            Some(name) => {
                let data: BTreeMap<String, Prop> = [
                    ("uri".to_string(), Prop::String(uri.into())),
                    (name, target),
                ]
                .into_iter()
                .collect();
                frame.props.insert(
                    "graphic".into(),
                    object([("graphicData", Prop::Object(data))]),
                );
            }
            None => self.finding(
                Code::PartInvalid,
                node,
                format!("the model has no {variant} in graphic data"),
            ),
        }
        frame
    }

    /// Reads one diagram part written as XML, reporting what the model could not take.
    fn diagram_part<T: Element + Default>(&mut self, node: &Node, key: &str, xml: &str) -> T {
        match typeslides_model::read_part(xml.as_bytes()) {
            Ok(v) => {
                self.check(node, key, &v, xml);
                v
            }
            Err(e) => {
                self.finding(Code::PartInvalid, node, format!("{key}: {}", e.message));
                T::default()
            }
        }
    }

    /// A diagram written as its four parts, as an imported deck writes it: child nodes of
    /// the data model, layout definition, quick style and color definition types, the
    /// drawing it was read with when it had one, and the frame that shows it
    /// (`graphicFrame`, `frame`, `name`).
    pub(super) fn diagram(&mut self, node: &Node) -> Node {
        let registry = self.registry;
        let index = self.counts().diagrams;
        let key = format!(
            "diagram:{}",
            node.key.clone().unwrap_or_else(|| index.to_string())
        );
        let mut parts: BTreeMap<String, &Node> = BTreeMap::new();
        for child in &node.children {
            match child {
                Child::Node(n) => {
                    parts.insert(n.component.clone(), n);
                }
                Child::Text(t) if t.trim().is_empty() => {}
                Child::Text(_) => self.finding(
                    Code::TextNotAllowed,
                    node,
                    format!("{key}: a Diagram holds its parts, not text"),
                ),
            }
        }
        let mut take = |ct: &str| parts.remove(&registry.component_name(ct));
        let (data, layout, style, colors) = (
            take(<dgm::DataModelRoot as Bound>::binding().ct),
            take(<dgm::DiagramDefinition as Bound>::binding().ct),
            take(<dgm::StyleDefinition as Bound>::binding().ct),
            take(<dgm::ColorTransform as Bound>::binding().ct),
        );
        let drawing = take(<dsp::Drawing as Bound>::binding().ct);
        let (Some(data), Some(layout), Some(style), Some(colors)) = (data, layout, style, colors)
        else {
            self.finding(
                Code::RequiredMissing,
                node,
                format!("{key}: a Diagram holds its data model, layout, quick style and colors"),
            );
            return Node::new(registry.component_name("p:CT_GraphicalObjectFrame"));
        };
        let (data, data_rels) = self.part::<dgm::DataModelRoot>(
            <dgm::DataModelRoot as Bound>::binding().ct,
            "dgm:dataModel",
            data,
            &key,
        );
        let (layout, layout_rels) = self.part::<dgm::DiagramDefinition>(
            <dgm::DiagramDefinition as Bound>::binding().ct,
            "dgm:layoutDef",
            layout,
            &key,
        );
        let (style, style_rels) = self.part::<dgm::StyleDefinition>(
            <dgm::StyleDefinition as Bound>::binding().ct,
            "dgm:styleDef",
            style,
            &key,
        );
        let (colors, colors_rels) = self.part::<dgm::ColorTransform>(
            <dgm::ColorTransform as Bound>::binding().ct,
            "dgm:colorsDef",
            colors,
            &key,
        );
        // The drawing an imported diagram was read with, kept as its cache.
        let (drawing, drawing_rels) = match drawing {
            Some(d) => {
                let (v, rels) = self.part::<dsp::Drawing>(
                    <dsp::Drawing as Bound>::binding().ct,
                    "dsp:drawing",
                    d,
                    &key,
                );
                (Some(v), rels)
            }
            None => (None, Vec::new()),
        };
        if [layout_rels, style_rels, colors_rels]
            .iter()
            .any(|r| !r.is_empty())
        {
            self.finding(
                Code::ValueInvalid,
                node,
                format!("{key}: a diagram's layout, style or colors part refers to a file"),
            );
        }
        self.diagrams.push(Held::new(Diagram {
            data,
            layout,
            style,
            colors,
            data_rels,
            drawing,
            drawing_rels,
        }));
        let mut frame_props = BTreeMap::new();
        for (k, v) in &node.props {
            match k.as_str() {
                "frame" | "name" | "graphicFrame" | "morph" | "descr" | "decorative" => {
                    frame_props.insert(k.clone(), v.clone());
                }
                other => self.unknown_prop(node, &key, "Diagram", other),
            }
        }
        let target = format!("diagram:{index}");
        let ids = object([
            ("rDm", Prop::String(target.clone())),
            ("rLo", Prop::String(target.clone())),
            ("rQs", Prop::String(target.clone())),
            ("rCs", Prop::String(target)),
        ]);
        self.graphic_frame(node, frame_props, DIAGRAM_URI, "dgm:relIds", ids)
    }

    /// A SmartArt: its `items` make the diagram's data model, `layout` and `colors` pick
    /// the definitions it is laid out with, and the graphic frame that shows it takes
    /// `frame` and `name`.
    pub(super) fn smartart(&mut self, node: &Node) -> Node {
        let index = self.counts().diagrams;
        let key = format!(
            "diagram:{}",
            node.key.clone().unwrap_or_else(|| index.to_string())
        );
        let mut frame_props = BTreeMap::new();
        for (k, v) in &node.props {
            match k.as_str() {
                "frame" | "name" | "morph" | "descr" | "decorative" => {
                    frame_props.insert(k.clone(), v.clone());
                }
                "layout" | "colors" | "items" => {}
                other => self.unknown_prop(node, &key, "SmartArt", other),
            }
        }
        let text = |name: &str, default: &str| match node.props.get(name) {
            Some(Prop::String(s)) => Some(s.clone()),
            None => Some(default.to_string()),
            _ => None,
        };
        let layout_name = text("layout", "list").unwrap_or_default();
        let accent = text("colors", "accent1").unwrap_or_default();
        let urn = self.registry.product().writing.smartart_urn;
        let layout = match smartart::layout(urn, &layout_name) {
            Some(xml) => xml,
            None => {
                self.finding(
                    Code::EnumInvalid,
                    node,
                    format!("{key}: layout is one of {}", smartart::LAYOUTS.join(", ")),
                );
                String::new()
            }
        };
        let colors = match smartart::colors(urn, &accent) {
            Some(xml) => xml,
            None => {
                self.finding(
                    Code::EnumInvalid,
                    node,
                    format!("{key}: colors is one of {}", smartart::COLORS.join(", ")),
                );
                String::new()
            }
        };
        let items = match node.props.get("items").map(smartart::items) {
            Some(Ok(items)) if !items.is_empty() => items,
            Some(Err(e)) => {
                self.finding(Code::ValueInvalid, node, format!("{key}: {e}"));
                Vec::new()
            }
            _ => {
                self.finding(
                    Code::RequiredMissing,
                    node,
                    format!("{key}: a SmartArt needs items"),
                );
                Vec::new()
            }
        };
        let identity = node
            .key
            .clone()
            .or_else(|| {
                let s = node.source.as_ref()?;
                self.positions_read = true;
                Some(format!("{}:{}:{}", s.file, s.line, s.column))
            })
            .unwrap_or_else(|| index.to_string());
        if !node
            .children
            .iter()
            .all(|c| matches!(c, Child::Text(t) if t.trim().is_empty()))
        {
            self.finding(
                Code::ChildNotAllowed,
                node,
                format!("{key}: a SmartArt takes its text from items, not children"),
            );
        }
        let data = smartart::data(urn, &identity, &layout_name, &accent, &items);
        let diagram = Diagram {
            data: self.diagram_part::<dgm::DataModelRoot>(node, &key, &data),
            layout: if layout.is_empty() {
                dgm::DiagramDefinition::default()
            } else {
                self.diagram_part(node, &key, &layout)
            },
            style: self.diagram_part(node, &key, &smartart::style(urn)),
            colors: if colors.is_empty() {
                dgm::ColorTransform::default()
            } else {
                self.diagram_part(node, &key, &colors)
            },
            // Made by the layout pass, which knows the frame's size and the fonts.
            drawing: None,
            ..Default::default()
        };
        self.diagrams.push(Held::new(diagram));
        let target = format!("diagram:{index}");
        let ids = object([
            ("rDm", Prop::String(target.clone())),
            ("rLo", Prop::String(target.clone())),
            ("rQs", Prop::String(target.clone())),
            ("rCs", Prop::String(target)),
        ]);
        self.graphic_frame(node, frame_props, DIAGRAM_URI, "dgm:relIds", ids)
    }
}
