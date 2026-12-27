# The presentation language server's words, made in the client's language (agent-authoring.md
# 「언어 서버」). A token the layout report gives (an edge, what placed an element, why it must be
# rendered) has its own message, the token itself in English.

# The hover of an element: what the build made of it.
# A token of the layout report no message names, as written.
hover-token = { $token }
hover-name = **{ $name }**{ $expanded }{ $path }
hover-made-several = 여기서 요소 { $count }개를 만듭니다. 첫 요소:
hover-frame = 위치 { $x }, { $y } · { $width } × { $height } { $unit } (배치: { $placed })
hover-placed-layout = 레이아웃
hover-placed-frame = 자체 위치
hover-placed-placeholder = 개체 틀
hover-placeholder = 개체 틀 { $kind }{ $idx }
hover-text-one = 1줄, 상자에 들어가는 줄 수 { $capacity }
hover-text-other = { $lines }줄, 상자에 들어가는 줄 수 { $capacity }
hover-text-one-past = 1줄, 상자에 들어가는 줄 수 { $capacity } ({ $past }줄 넘침)
hover-text-other-past = { $lines }줄, 상자에 들어가는 줄 수 { $capacity } ({ $past }줄 넘침)
hover-size-written = 크기 { $size }pt(원문에 쓴 값)
hover-size-written-drawn = 크기 { $size }pt(원문에 쓴 값), 그린 크기 { $drawn }pt
hover-size-inherited-from = 크기 { $size }pt({ $from }에서 상속)
hover-size-inherited-from-drawn = 크기 { $size }pt({ $from }에서 상속), 그린 크기 { $drawn }pt
hover-size-inherited = 크기 { $size }pt(상속)
hover-size-inherited-drawn = 크기 { $size }pt(상속), 그린 크기 { $drawn }pt
hover-fits = { $size }pt에서 상자에 맞음
hover-font-substitute = { $requested } 대신 { $substitute } 글꼴로 측정
hover-past-left = 왼쪽 가장자리를 { $distance } { $unit } 넘음
hover-past-top = 위쪽 가장자리를 { $distance } { $unit } 넘음
hover-past-right = 오른쪽 가장자리를 { $distance } { $unit } 넘음
hover-past-bottom = 아래쪽 가장자리를 { $distance } { $unit } 넘음
hover-render-to-judge = 렌더링해야 판정할 수 있음: { $reasons }
hover-reason-chart = 차트
hover-reason-smartart = SmartArt
hover-reason-picture-effect = 그림 효과
hover-reason-transform = 변형
hover-reason-kept-warning = 보존 경고
hover-reason-background-not-solid = 단색이 아닌 배경

# The inlay after an element's opening tag.
inlay-frame = { $width } × { $height } { $unit }
inlay-frame-one = { $width } × { $height } { $unit } · 1줄
inlay-frame-other = { $width } × { $height } { $unit } · { $lines }줄
inlay-frame-one-over = { $width } × { $height } { $unit } · 1줄 · { $over }줄 넘침
inlay-frame-other-over = { $width } × { $height } { $unit } · { $lines }줄 · { $over }줄 넘침

# A component's tier, as a completion's detail names it.
tier-authoring = 작성용
tier-primitive = 기본 요소
tier-preserved = 보존

# The code lenses over a slide.
lens-render = 렌더링
lens-layout-report = 배치 보고서

# The details of the font names a font prop offers.
value-theme-heading-font = 테마 제목 글꼴
value-theme-body-font = 테마 본문 글꼴
value-theme-heading-font-east-asian = 테마 제목 글꼴(동아시아)
value-theme-body-font-east-asian = 테마 본문 글꼴(동아시아)
value-script-font = { $script } 글꼴

# Why a rename is refused.
rename-no-deck = 열린 프레젠테이션이 없습니다
rename-not-built = 프레젠테이션을 아직 빌드하지 않았습니다
rename-not-evaluated = 프레젠테이션을 평가할 수 없습니다
rename-not-parsed = 파일을 해석할 수 없습니다
rename-nothing-here = 이 위치에 키나 ID가 없습니다
rename-not-a-name = { $attribute }은(는) 키나 ID가 아닙니다
rename-empty = 이름을 입력하세요
rename-taken = 「{ $name }」은(는) 이미 쓰고 있는 이름입니다
rename-not-in-build = 이 요소가 마지막 빌드에 없습니다
rename-not-literal = { $file }:{ $line }의 { $attribute } 값이 리터럴로 쓰이지 않았습니다. 그곳에서 이름을 바꾸세요
rename-edited = 마지막 빌드 뒤의 편집이 이름을 바꿀 곳을 고쳤습니다
