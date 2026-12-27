//! The source edits only a presentation has, stated by what they do: the animation effects of
//! a slide, the ink drawn on it, and hiding a slide from the slide show. Each answers
//! `Patch`es as the shared edits do.

mod animate;
mod hidden;
mod ink;

pub use animate::{
    AnimateSource, Attributes, EffectChange, EffectCopy, EffectEdit, EffectSource, EffectValue,
    KEPT, PastedOn, Unfit, WrittenTrigger, add_effect, add_effect_for_shape, animate_source,
    animate_source_in, change_effects, code_without_prop, edit_effects, effects_after, move_effect,
    paste_effects, remove_effect, sequence, set_effect_prop,
};
pub use hidden::set_slide_hidden;
pub use ink::{
    CONTENT_PART_MODULE, InkBox, InkElement, PRESERVED_MODULE, add_ink, applied, find_ink,
    move_ink, remove_ink,
};
