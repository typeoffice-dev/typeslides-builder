//! A presentation's registration: its package and library, its schema rows and extensions, its
//! structure tables, its codes, its writing rules and its reference tables.

use typecore_model::relationship::RelKind;
use typecore_ooxml::TypeBinding;
use typecore_registry::{
    ElementTypeNames, Node, NonVisualPaths, PRESENTATION_CODES, ProductComponents, ProductWriting,
    Prop, StatedRelKind, Units,
};
use typeslides_model::deck::{INK_ACTION_RELATIONSHIP, SLIDE_RELATIONSHIP};
use typeslides_model::facets::PRESENTATION_FACETS;
use typeslides_model::schema::{self, PRESENTATION_EXTENSIONS};

use crate::library::saved_timing;
use crate::{
    ALIASES, CHILD_WRAPS, PACKAGE_WRITER_SETS, PRESENTATION_REL_ATTRIBUTES,
    PRESENTATION_SHAPE_REFERENCES, RESERVED_NAMES, TEXT_SLOTS, WRAP_PROPS, convenience, tags,
    transition,
};

/// The package a presentation imports its components from, as a literal, for the module
/// names written under it (`concat!(presentation_package!(), "/preserved")`).
#[macro_export]
macro_rules! presentation_package {
    () => {
        "@typeslides/components"
    };
}

/// The package of a presentation's library contracts and designs, as a literal.
#[macro_export]
macro_rules! presentation_library {
    () => {
        "@typeslides/library"
    };
}

/// A presentation's registration.
pub const PRESENTATION_COMPONENTS: ProductComponents = ProductComponents {
    package: presentation_package!(),
    library: Some(presentation_library!()),
    // TypeSlides's package names, which every deck written before TypeSlides imports: they
    // build as the packages they stand for, with an `import-renamed` warning.
    aliases: &[
        ("@slideglance/components", presentation_package!()),
        ("@slideglance/library", presentation_library!()),
    ],
    bindings: schema::bindings,
    tokens: schema::token_bindings,
    extensions: &PRESENTATION_EXTENSIONS,
    facets: &PRESENTATION_FACETS,
    child_wraps: CHILD_WRAPS,
    wrap_props: WRAP_PROPS,
    text_slots: TEXT_SLOTS,
    reserved_names: RESERVED_NAMES,
    type_aliases: ALIASES,
    element_types: ElementTypeNames {
        element: "TypeSlidesElement",
        elements: "TypeSlidesElements",
        node: "TypeSlidesNode",
        text: "TypeSlidesText",
    },
    codes: PRESENTATION_CODES,
    non_visual: NonVisualPaths {
        containers: &[
            "p:nvSpPr",
            "p:nvPicPr",
            "p:nvGraphicFramePr",
            "p:nvGrpSpPr",
            "p:nvCxnSpPr",
        ],
    },
    writing: ProductWriting {
        conveniences: convenience::CONVENIENCE,
        morph: convenience::MORPH,
        expand: convenience::expand,
        without_conveniences: convenience::without_conveniences,
        sketched_types: &["p:CT_Shape", "p:CT_Picture"],
        sketch_requested: convenience::sketch_requested,
        write_sketch_path: convenience::write_sketch_path,
        authored_defaults: convenience::authored_defaults,
        fold_alternate,
        part_attributes: &[("p:CT_TagsData", "r:id")],
        write_part: tags::write_tag_list,
        new_parts: tags::new_parts,
        smartart_urn: "urn:typeslides.dev/smartart",
    },
    rel_attributes: PRESENTATION_REL_ATTRIBUTES,
    shape_references: PRESENTATION_SHAPE_REFERENCES,
    package_writer_sets: PACKAGE_WRITER_SETS,
    stated_rel_kinds: STATED_REL_KINDS,
    units: Some(SLIDE_UNITS),
    element_path_example: "Presentation[0]/Section[1]/Slide[\"intro\"]",
};

/// The prop alternate content of a part stands for: its transition or its timing.
fn fold_alternate(ty: &TypeBinding, node: &Node) -> Option<(String, Prop)> {
    transition::fold(ty, node).or_else(|| saved_timing::fold(ty, node))
}

/// What a content part's reference states before an ink action file's path: the strokes of a
/// recording, which PowerPoint relates by the inkAction type (playback.md 「녹음한 잉크」).
pub const INK_ACTION_PREFIX: &str = "inkAction:";

/// The relationship kinds a presentation's references state before their targets.
const STATED_REL_KINDS: &[StatedRelKind] = &[StatedRelKind {
    prefix: INK_ACTION_PREFIX,
    attribute: RelKind::Ink,
    kind: INK_ACTION_RELATIONSHIP,
}];

/// A presentation's build unit: the slide, referred to as `slide:<key>`.
const SLIDE_UNITS: Units = Units {
    root: "p:CT_Slide",
    prefix: "slide",
    kind: SLIDE_RELATIONSHIP,
};

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use typecore_model::relationship::RelKind;
    use typecore_registry::{CORE_CODES, Code, CodeSpec, RegistrationError};

    use crate::Registry;

    use super::*;

    #[test]
    fn the_presentation_registration_is_sound_and_a_broken_one_is_named() {
        assert_eq!(PRESENTATION_COMPONENTS.check(), Ok(()));
        let shared = ProductComponents {
            codes: &CORE_CODES[..1],
            ..PRESENTATION_COMPONENTS
        };
        assert_eq!(
            shared.check(),
            Err(RegistrationError::SharedCode(CORE_CODES[0].code.as_str()))
        );
        let twice = [PRESENTATION_CODES[0], PRESENTATION_CODES[0]];
        let twice: &'static [CodeSpec] = Box::leak(Box::new(twice));
        let doubled = ProductComponents {
            codes: twice,
            ..PRESENTATION_COMPONENTS
        };
        assert_eq!(
            doubled.check(),
            Err(RegistrationError::DuplicateCode(
                PRESENTATION_CODES[0].code.as_str()
            ))
        );
        let to_itself = ProductComponents {
            aliases: &[("@typeslides/components", "@typeslides/components")],
            ..PRESENTATION_COMPONENTS
        };
        assert_eq!(
            to_itself.check(),
            Err(RegistrationError::AliasIsPackage("@typeslides/components"))
        );
        let elsewhere = ProductComponents {
            aliases: &[("@old/components", "@other/components")],
            ..PRESENTATION_COMPONENTS
        };
        assert_eq!(
            elsewhere.check(),
            Err(RegistrationError::AliasTarget {
                alias: "@old/components",
                target: "@other/components"
            })
        );
        let renamed = ProductComponents {
            aliases: &[("@old/components", "@typeslides/components")],
            ..PRESENTATION_COMPONENTS
        };
        assert_eq!(renamed.check(), Ok(()));
        let unbound = ProductComponents {
            writing: ProductWriting {
                conveniences: &[("x:CT_Nothing", "fill", "", "spPr.solidFill")],
                ..PRESENTATION_COMPONENTS.writing
            },
            ..PRESENTATION_COMPONENTS
        };
        assert_eq!(
            unbound.check(),
            Err(RegistrationError::ConvenienceType("x:CT_Nothing"))
        );
        let twice = ProductComponents {
            writing: ProductWriting {
                conveniences: &[
                    ("p:CT_Shape", "fill", "", "spPr.solidFill"),
                    ("p:CT_Shape", "fill", "", "spPr.solidFill"),
                ],
                ..PRESENTATION_COMPONENTS.writing
            },
            ..PRESENTATION_COMPONENTS
        };
        assert_eq!(
            twice.check(),
            Err(RegistrationError::DuplicateConvenience {
                ct: "p:CT_Shape",
                prop: "fill"
            })
        );
        let unsketched = ProductComponents {
            writing: ProductWriting {
                sketched_types: &["x:CT_Nothing"],
                ..PRESENTATION_COMPONENTS.writing
            },
            ..PRESENTATION_COMPONENTS
        };
        assert_eq!(
            unsketched.check(),
            Err(RegistrationError::SketchedType("x:CT_Nothing"))
        );
        let shared_row = ProductComponents {
            shape_references: &[("a:CT_Connection", "id")],
            ..PRESENTATION_COMPONENTS
        };
        assert_eq!(
            shared_row.check(),
            Err(RegistrationError::DuplicateReference {
                ct: "a:CT_Connection",
                attribute: "id"
            })
        );
        let rel_twice = ProductComponents {
            rel_attributes: &[
                ("p:CT_Control", "r:id", RelKind::Control),
                ("p:CT_Control", "r:id", RelKind::Control),
            ],
            ..PRESENTATION_COMPONENTS
        };
        assert_eq!(
            rel_twice.check(),
            Err(RegistrationError::DuplicateReference {
                ct: "p:CT_Control",
                attribute: "r:id"
            })
        );
        let unbound_reference = ProductComponents {
            rel_attributes: &[("x:CT_Nothing", "r:id", RelKind::Control)],
            ..PRESENTATION_COMPONENTS
        };
        assert_eq!(
            unbound_reference.check(),
            Err(RegistrationError::ReferenceType("x:CT_Nothing"))
        );
        let not_referring = ProductComponents {
            writing: ProductWriting {
                part_attributes: &[("p:CT_Shape", "id")],
                ..PRESENTATION_COMPONENTS.writing
            },
            ..PRESENTATION_COMPONENTS
        };
        assert_eq!(
            not_referring.check(),
            Err(RegistrationError::PartAttribute {
                ct: "p:CT_Shape",
                attribute: "id"
            })
        );
        let unbound_unit = ProductComponents {
            units: Some(Units {
                root: "x:CT_Nothing",
                ..SLIDE_UNITS
            }),
            ..PRESENTATION_COMPONENTS
        };
        assert_eq!(
            unbound_unit.check(),
            Err(RegistrationError::UnitRoot("x:CT_Nothing"))
        );
        let plain = ProductComponents {
            writing: ProductWriting::NONE,
            ..PRESENTATION_COMPONENTS
        };
        assert_eq!(plain.check(), Ok(()));
        assert_eq!(
            renamed.resolve_specifier("@old/components/preserved"),
            "@typeslides/components/preserved"
        );
        assert_eq!(
            renamed.resolve_specifier("@old/components"),
            "@typeslides/components"
        );
        assert_eq!(
            renamed.resolve_specifier("@old/componentsx"),
            "@old/componentsx"
        );
        assert!(matches!(
            PRESENTATION_COMPONENTS.resolve_specifier("@typeslides/components"),
            Cow::Borrowed(_)
        ));
    }

    #[test]
    fn the_presentation_registry_answers_every_code() {
        let registry = Registry::shared();
        for code in Code::ALL {
            let spec = registry
                .code(code.as_str())
                .expect("every code is registered");
            assert_eq!(
                (spec.code, spec.severity, spec.family, spec.type_expressible),
                (
                    *code,
                    code.severity(),
                    code.family(),
                    code.type_expressible()
                )
            );
        }
        assert!(registry.code("no-such-code").is_none());
    }
}
