# `typeslides render`의 재생 위치 옵션이 사람에게 보이는 글. 한 줄에 메시지 하나이고 키는 바뀌지 않는다.
# 중괄호 값은 명령이 채운다. 영어 파일에 같은 키가 있다.
render-at-takes = --at에는 슬라이드, 단계, 시각(ms)이 필요합니다: --at <슬라이드> <단계> <ms> 또는 --at <슬라이드>,<단계>,<ms>
render-transition-takes = --transition에는 슬라이드와 시각(ms)이 필요합니다: --transition <슬라이드> <ms> 또는 --transition <슬라이드>,<ms>
render-whole-number = {option}의 단계와 시각은 정수여야 합니다: `{value}`
render-position-alone = --at과 --transition은 쇼의 위치를 그리므로 --notes나 --slide와 함께 쓸 수 없습니다
render-no-such-slide = 덱에 `{slide}` 슬라이드가 없습니다. 슬라이드는 키나 1부터 센 순서로 지정하며, 덱의 슬라이드는 {slides}입니다
render-no-such-step = {slide}번 슬라이드의 단계는 {steps}개이며 0부터 셉니다. {step}단계가 없습니다
render-first-slide = 첫 슬라이드는 앞에 슬라이드가 없어 화면 전환을 그릴 수 없습니다
render-no-transition = {slide}번 슬라이드에는 화면 전환이 없습니다. 바로 표시됩니다
render-undrawn = {slide}번 슬라이드: PowerPoint와 같이 아무것도 그리지 않았습니다: {what}
render-approximated = {slide}번 슬라이드: 근사로 그렸습니다: {what}
render-trigger-takes = --trigger에는 트리거 시퀀스, 그 클릭, 시각(ms)이 필요하며 모두 0부터 셉니다: --trigger <시퀀스> <클릭> <ms> 또는 --trigger <시퀀스>,<클릭>,<ms>
render-trigger-after-at = --trigger는 바로 앞 --at에 재생한 트리거 시퀀스를 더하므로 앞에 --at이 있어야 합니다
render-no-such-trigger = {slide}번 슬라이드의 트리거 시퀀스는 {sequences}개이며 0부터 셉니다. {sequence}번 시퀀스에 {click}번 클릭이 없습니다
