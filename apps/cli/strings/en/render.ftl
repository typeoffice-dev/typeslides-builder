# The text of `typeslides render`'s playback options, one message per line, keyed by a stable identifier.
# Values in braces are filled in by the command. The Korean file holds the same keys.
render-at-takes = --at takes a slide, a step and a time in ms: --at <slide> <step> <ms> or --at <slide>,<step>,<ms>
render-transition-takes = --transition takes a slide and a time in ms: --transition <slide> <ms> or --transition <slide>,<ms>
render-whole-number = {option} takes whole numbers for its step and time, not `{value}`
render-position-alone = --at and --transition draw the show's positions and cannot be combined with --notes or --slide
render-no-such-slide = the deck has no slide `{slide}`; name a slide by its key or its place from 1; its slides are {slides}
render-no-such-step = slide {slide} has {steps} step(s), numbered from 0; there is no step {step}
render-first-slide = the first slide has no slide before it to change from, so it has no transition to draw
render-no-transition = slide {slide} states no transition: it shows at once
render-undrawn = slide {slide}: drawn as nothing, as PowerPoint draws it: {what}
render-approximated = slide {slide}: drawn approximately: {what}
render-trigger-takes = --trigger takes a trigger sequence, its click and a time in ms, each from 0: --trigger <sequence> <click> <ms> or --trigger <sequence>,<click>,<ms>
render-trigger-after-at = --trigger adds a trigger sequence played to the --at before it, and needs one
render-no-such-trigger = slide {slide} has {sequences} trigger sequence(s), numbered from 0; sequence {sequence} has no click {click}
