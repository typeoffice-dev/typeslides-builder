# `typeslides migrate-designs`의 글자. 한 줄에 메시지 하나이고 고정 식별자를 키로 쓴다. 중괄호 안의 값은
# 명령이 채운다. 영어 파일과 같은 키를 둔다.
migrate-help-1 = typeslides migrate-designs <deck-folder> [--check] [--ui-language en|ko] [--json]
migrate-help-2 = 덱의 별칭 태그(ChevronSteps)를 모두 컴포넌트 태그와 디자인(<ProcessSteps design="chevron">)으로 바꾸고, 컴포넌트를 가져오며, 더는 별칭을 쓰지 않는 import에서 별칭을 뺍니다. 바꾼 요소를 가리키는 변형 파일의 출처 키도 같은 실행에서 고칩니다.
migrate-help-3 =   --check                 바뀔 목록만 보여 주고 아무것도 쓰지 않습니다
migrate-help-4 =   --ui-language en|ko     이 도구가 표시하는 글자의 언어(기본 en)
migrate-help-5 =   --json                 보고를 JSON으로 출력합니다
migrate-row = {file}:{line} <{alias}> -> <{component} design="{design}">
migrate-key = 키 {from} -> {to}
migrate-none = 바꿀 별칭 태그가 없습니다
migrate-checked = 별칭 호출 {count}개를 바꿀 수 있습니다. 아무것도 쓰지 않았습니다
migrate-written = 쓴 파일: {files}
migrate-refused = 거부했습니다. 파일은 그대로입니다:
migrate-error-usage = typeslides migrate-designs: {reason}
migrate-error-needs-deck = <deck-folder>가 필요합니다
migrate-error-unknown-option = 알 수 없는 옵션 `{option}`
migrate-error-language = --ui-language는 en이나 ko를 받습니다. `{value}`는 받지 않습니다
migrate-error = typeslides migrate-designs: {reason}
