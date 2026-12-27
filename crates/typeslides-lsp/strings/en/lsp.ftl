# The presentation language server's words, made in the client's language (agent-authoring.md
# 「언어 서버」). A token the layout report gives (an edge, what placed an element, why it must be
# rendered) has its own message, the token itself in English.

# The hover of an element: what the build made of it.
# A token of the layout report no message names, as written.
hover-token = { $token }
hover-name = **{ $name }**{ $expanded }{ $path }
hover-made-several = { $count } elements are made here; the first:
hover-frame = at { $x }, { $y } · { $width } × { $height } { $unit } (placed by { $placed })
hover-placed-layout = layout
hover-placed-frame = frame
hover-placed-placeholder = placeholder
hover-placeholder = placeholder { $kind }{ $idx }
hover-text-one = 1 line, the box holds { $capacity }
hover-text-other = { $lines } lines, the box holds { $capacity }
hover-text-one-past = 1 line, the box holds { $capacity } ({ $past } past it)
hover-text-other-past = { $lines } lines, the box holds { $capacity } ({ $past } past it)
hover-size-written = size { $size } pt as written
hover-size-written-drawn = size { $size } pt as written, drawn at { $drawn } pt
hover-size-inherited-from = size { $size } pt inherited from { $from }
hover-size-inherited-from-drawn = size { $size } pt inherited from { $from }, drawn at { $drawn } pt
hover-size-inherited = size { $size } pt inherited
hover-size-inherited-drawn = size { $size } pt inherited, drawn at { $drawn } pt
hover-fits = fits its box at { $size } pt
hover-font-substitute = { $requested } measured in { $substitute }
hover-past-left = past the left edge by { $distance } { $unit }
hover-past-top = past the top edge by { $distance } { $unit }
hover-past-right = past the right edge by { $distance } { $unit }
hover-past-bottom = past the bottom edge by { $distance } { $unit }
hover-render-to-judge = render to judge: { $reasons }
hover-reason-chart = chart
hover-reason-smartart = smartart
hover-reason-picture-effect = picture-effect
hover-reason-transform = transform
hover-reason-kept-warning = kept-warning
hover-reason-background-not-solid = background-not-solid

# The inlay after an element's opening tag.
inlay-frame = { $width } × { $height } { $unit }
inlay-frame-one = { $width } × { $height } { $unit } · 1 line
inlay-frame-other = { $width } × { $height } { $unit } · { $lines } lines
inlay-frame-one-over = { $width } × { $height } { $unit } · 1 line · { $over } over
inlay-frame-other-over = { $width } × { $height } { $unit } · { $lines } lines · { $over } over

# A component's tier, as a completion's detail names it.
tier-authoring = authoring
tier-primitive = primitive
tier-preserved = preserved

# The code lenses over a slide.
lens-render = render
lens-layout-report = layout report

# The details of the font names a font prop offers.
value-theme-heading-font = theme heading font
value-theme-body-font = theme body font
value-theme-heading-font-east-asian = theme heading font, East Asian
value-theme-body-font-east-asian = theme body font, East Asian
value-script-font = { $script } font

# Why a rename is refused.
rename-no-deck = no deck
rename-not-built = the deck is not built yet
rename-not-evaluated = the deck does not evaluate
rename-not-parsed = the file does not parse
rename-nothing-here = no key or id is at the position
rename-not-a-name = { $attribute } is not a key or an id
rename-empty = the name is empty
rename-taken = the name "{ $name }" is already in use
rename-not-in-build = the element is not in the last build
rename-not-literal = { $attribute } at { $file }:{ $line } is not written as a literal; rename it there
rename-edited = an edit since the last build went through a place to rename
