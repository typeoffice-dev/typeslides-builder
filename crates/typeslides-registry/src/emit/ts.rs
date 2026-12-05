//! TypeScript text: types as each declaration file writes them, and the declarations of
//! components made from their metadata records.

use std::fmt::Write as _;

use crate::meta::{
    ANY_PARENT, Accept, ChildRule, ComponentMeta, LayoutProps, PropMeta, PropSource, TsType,
};
use crate::{PRESENTATION_COMPONENTS, Registry};
use typecore_registry::ElementTypeNames;

/// How one declaration file names the shared types: behind a namespace prefix, and with
/// its unit mode.
#[derive(Clone, Copy)]
pub(super) struct Ctx {
    /// `""` inside `schema.d.ts`, `"S."` in an entry that imports it as `S`.
    pub prefix: &'static str,
    /// The type arguments a unit-aware type takes: `"<U>"` inside `schema.d.ts`, `""` in
    /// the main entry (the default, authored units), `"<\"file\">"` in the primitive and
    /// preserved entries.
    pub mode: &'static str,
}

pub(super) const SCHEMA: Ctx = Ctx {
    prefix: "",
    mode: "<U>",
};
pub(super) const AUTHORED: Ctx = Ctx {
    prefix: "S.",
    mode: "",
};
pub(super) const FILE: Ctx = Ctx {
    prefix: "S.",
    mode: "<\"file\">",
};

/// Types whose values hold a unit, which take the unit mode as their argument.
pub(super) const UNIT_AWARE: &[&str] = &[
    "Length",
    "Percent",
    "WholePercent",
    "Angle",
    "FontSize",
    "TextPoint",
    "Measure",
    "AdjCoordinate",
    "AnimateValueTime",
    "Color",
    "ColorTransforms",
    "Fill",
    "Line",
    "Frame",
    "Crop",
    "Bullet",
    "Size",
    "LevelStyle",
    "TextStyles",
    "PlaceholderSpec",
    "CustomGeometry",
    "FillMode",
    "LayoutLength",
    "LayoutContainerProps",
    "LayoutItemProps",
    "ChartSeries",
    "TableCellSpec",
    "DataTableCells",
];

/// The other types `schema.d.ts` declares, which an entry names behind its prefix.
pub(super) const SHARED: &[&str] = &[
    "UnitMode",
    "LengthUnit",
    "Tags",
    "VariantMatch",
    "AreaSpec",
    "SchemeColor",
    "TextUnderlineType",
    "TextStrikeType",
    "PresetGeometry",
    "PresetLineDash",
    "PresetPattern",
    "Geometry",
    "Font",
    "GeometryPath",
    "ConnectionEnd",
    "PictureCorrections",
    "Hyperlink",
    "HeaderFooterShown",
    "Align",
    "Spacing",
    "ListItem",
    "SmartArtItem",
    "LaneItem",
    "ChartLegend",
    "EffectStart",
    "Side",
    "Residue",
    "ResidueValue",
    "CommentReply",
    "PreservedPart",
    "PackageKind",
    "Package",
    "DeckLayouts",
    "LayoutId",
    "PlaceholderType",
    PRESENTATION_COMPONENTS.element_types.element,
    PRESENTATION_COMPONENTS.element_types.node,
    PRESENTATION_COMPONENTS.element_types.text,
    PRESENTATION_COMPONENTS.element_types.elements,
    "Component",
];

/// `ts` with every shared type behind the prefix and every unit-aware type and props
/// interface given the mode. Text inside string and template literals is left alone.
pub(super) fn qualify(ts: &str, ctx: Ctx) -> String {
    let mut out = String::new();
    let chars: Vec<char> = ts.chars().collect();
    let mut i = 0;
    let mut quote: Option<char> = None;
    while i < chars.len() {
        let c = chars[i];
        if let Some(q) = quote {
            out.push(c);
            if c == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        if c == '"' || c == '`' {
            quote = Some(c);
            out.push(c);
            i += 1;
            continue;
        }
        if c.is_ascii_alphabetic() || c == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            let after_dot = start > 0 && chars[start - 1] == '.';
            let generic = chars.get(i) == Some(&'<');
            let unit = UNIT_AWARE.contains(&word.as_str());
            let props = word.ends_with("Props") && word.len() > "Props".len();
            if !after_dot && (unit || props || SHARED.contains(&word.as_str())) {
                out.push_str(ctx.prefix);
                out.push_str(&word);
                if (unit || props) && !generic {
                    out.push_str(ctx.mode);
                }
            } else {
                out.push_str(&word);
            }
            continue;
        }
        out.push(c);
        i += 1;
    }
    out
}

/// The props interface of a complex type's component, as `ctx` names it.
pub(super) fn props_ref(registry: &Registry, ct: &str, ctx: Ctx) -> String {
    format!(
        "{}{}Props{}",
        ctx.prefix,
        registry.component_name(ct),
        ctx.mode
    )
}

pub(super) fn render(registry: &Registry, t: &TsType, ctx: Ctx) -> String {
    match t {
        TsType::Name(n) => qualify(n, ctx),
        TsType::Literals(values) => values
            .iter()
            .map(|v| format!("{v:?}"))
            .collect::<Vec<_>>()
            .join(" | "),
        TsType::Array(inner) => {
            let inner = render(registry, inner, ctx);
            if inner.contains(' ') {
                format!("({inner})[]")
            } else {
                format!("{inner}[]")
            }
        }
        TsType::Object(fields) => {
            let fields: Vec<String> = fields
                .iter()
                .map(|f| {
                    format!(
                        "{}{}: {}",
                        f.name,
                        if f.optional { "?" } else { "" },
                        render(registry, &f.ty, ctx)
                    )
                })
                .collect();
            format!("{{ {} }}", fields.join("; "))
        }
        TsType::Union(members) => members
            .iter()
            .map(|m| render(registry, m, ctx))
            .collect::<Vec<_>>()
            .join(" | "),
        TsType::Props(ct) => props_ref(registry, ct, ctx),
        TsType::PropsOmit(ct, keys) => format!(
            "Omit<{}, {}>",
            props_ref(registry, ct, ctx),
            keys.iter()
                .map(|k| format!("{k:?}"))
                .collect::<Vec<_>>()
                .join(" | ")
        ),
        TsType::PropOf(ct, key) => format!("{}[{key:?}]", props_ref(registry, ct, ctx)),
        TsType::Residue(ct) => format!("{}Residue<{}>", ctx.prefix, props_ref(registry, ct, ctx)),
    }
}

/// What a component takes as `children`, by the kinds of children it accepts: none,
/// text only, elements only, or both. The components any parent takes do not count.
pub(super) fn children_type(
    text: bool,
    elements: bool,
    names: &ElementTypeNames,
    ctx: Ctx,
) -> String {
    let p = ctx.prefix;
    match (text, elements) {
        (false, false) => "never".into(),
        (true, false) => format!("{p}{}", names.text),
        (false, true) => format!("{p}{}", names.elements),
        (true, true) => format!("{p}{}", names.node),
    }
}

/// The kinds of children a component takes: `(text, elements)`.
pub(super) fn children_kinds(registry: &Registry, name: &str) -> (bool, bool) {
    // A component whose children are its parent's takes whatever a parent takes.
    if let Some(ChildRule::Slots(slots)) = registry.children_of(name)
        && slots.iter().any(|s| s.accept.contains(&Accept::Parent))
    {
        return (true, true);
    }
    let accepted = registry.accepted(name).unwrap_or_default();
    let elements = accepted
        .components
        .iter()
        .any(|c| !ANY_PARENT.contains(&c.as_str()));
    (accepted.text, elements)
}

/// A JSDoc comment of `lines`, indented by `indent`; empty lines are paragraph breaks.
pub(super) fn jsdoc(lines: &[String], indent: &str) -> String {
    let lines: Vec<&String> = lines.iter().collect();
    match lines.as_slice() {
        [] => String::new(),
        [one] => format!("{indent}/** {one} */\n"),
        _ => {
            let mut out = format!("{indent}/**\n");
            for l in lines {
                if l.is_empty() {
                    let _ = writeln!(out, "{indent} *");
                } else {
                    let _ = writeln!(out, "{indent} * {l}");
                }
            }
            let _ = writeln!(out, "{indent} */");
            out
        }
    }
}

/// The JSDoc lines of a declared prop: its description, then its unit, range and default.
pub(super) fn prop_doc(p: &PropMeta) -> Vec<String> {
    let mut lines = vec![p.description.to_string()];
    let mut facts = Vec::new();
    if let Some(u) = p.unit {
        facts.push(format!("Unit: {}.", u.as_str()));
    }
    match p.range.map(|r| (r.min, r.max)) {
        Some((Some(min), Some(max))) => facts.push(format!("Range: {min} to {max}.")),
        Some((Some(min), None)) => facts.push(format!("Range: at least {min}.")),
        Some((None, Some(max))) => facts.push(format!("Range: at most {max}.")),
        _ => {}
    }
    if let Some(d) = p.default {
        facts.push(format!("Default: `{d}`."));
    }
    if !facts.is_empty() {
        lines.push(facts.join(" "));
    }
    lines
}

/// The JSDoc lines of a component: its intent, when to use it and what to use instead,
/// and the complex type it writes last.
pub(super) fn component_doc(meta: &ComponentMeta) -> Vec<String> {
    let mut lines = vec![meta.summary.to_string()];
    if let Some(g) = meta.guidance {
        lines.push(String::new());
        lines.push(format!("Use when: {}", g.use_when));
        if !g.instead.is_empty() {
            let instead: Vec<String> = g
                .instead
                .iter()
                .map(|(when, c)| format!("`{c}` for {when}"))
                .collect();
            lines.push(format!("Instead: {}.", instead.join("; ")));
        }
    }
    if let Some(ct) = meta.ct {
        lines.push(format!("`{ct}`"));
    }
    lines
}

/// The props type a component declaration takes, from its record.
pub(super) fn component_props(registry: &Registry, meta: &ComponentMeta, ctx: Ctx) -> String {
    let layout = match meta.layout {
        LayoutProps::None => String::new(),
        LayoutProps::Item => format!(" & {}", qualify("LayoutItemProps", ctx)),
        LayoutProps::Container => format!(" & {}", qualify("LayoutContainerProps", ctx)),
        LayoutProps::ContainerItem => format!(
            " & {} & {}",
            qualify("LayoutContainerProps", ctx),
            qualify("LayoutItemProps", ctx)
        ),
    };
    let declared = |list: &[PropMeta], children: bool| -> String {
        let mut out = String::from("{\n");
        for p in list {
            out.push_str(&jsdoc(&prop_doc(p), "  "));
            let optional =
                p.group != crate::meta::PropGroup::Required && p.name != crate::meta::ANY_FIELD;
            let _ = writeln!(
                out,
                "  {}{}: {};",
                p.name,
                if optional { "?" } else { "" },
                render(registry, &p.ts, ctx)
            );
        }
        if children {
            let (text, elements) = children_kinds(registry, &meta.name);
            let _ = writeln!(
                out,
                "  children?: {};",
                children_type(text, elements, &registry.product().element_types, ctx)
            );
        }
        out.push('}');
        out
    };
    let body = match meta.props {
        PropSource::Schema(ct) => format!(
            "{} & {}",
            props_ref(registry, ct, ctx),
            qualify("MarkupCompatibilityProps", ctx)
        ),
        PropSource::Declared(list) => declared(list, true),
        PropSource::DeclaredOver {
            over,
            omit,
            declared: list,
        } => {
            let mut omitted: Vec<&str> = omit.to_vec();
            omitted.push("children");
            let omitted: Vec<String> = omitted.iter().map(|k| format!("{k:?}")).collect();
            let rest = format!(
                "Omit<{}, {}>",
                props_ref(registry, over, ctx),
                omitted.join(" | ")
            );
            format!("{rest} & {}", declared(list, true))
        }
    };
    format!("{body}{layout}")
}

/// `export declare const Name: Component<…>;` with its JSDoc.
pub(super) fn declare(registry: &Registry, meta: &ComponentMeta, ctx: Ctx) -> String {
    format!(
        "{}export declare const {}: {}Component<{}>;\n",
        jsdoc(&component_doc(meta), ""),
        meta.name,
        ctx.prefix,
        component_props(registry, meta, ctx)
    )
}
