# `typeslides paginate`의 글자. 한 줄에 메시지 하나이고 고정 식별자를 키로 쓴다. 중괄호 안의 값은
# 명령이 채운다. 영어 파일과 같은 키를 둔다.
paginate-help-1 = typeslides paginate <deck-folder> [--max-rounds <n>] [--full] [--jobs <n>] [--ui-language en|ko] [--json]
paginate-help-2 = .typeslides/paginate.json에 적은 원고를 덱의 쪽 슬라이드에 나누어 담습니다. 빌드해서 쪽마다 본문 상자를 재고, 모든 쪽이 상자에 들어가고 마지막 쪽을 뺀 모든 쪽이 가득 찰 때까지 쪽 나눔을 옮긴 뒤 쪽 모듈을 씁니다. 수렴한 결과는 측정에 쓴 입력 전체를 키로 .typeslides/paginate/에 캐시합니다. 수렴하기 전에 멈춘 실행은 모듈과 캐시를 쓰지 않고, 정리되지 않은 쪽을 알리고 1로 끝납니다.
paginate-help-3 =   --max-rounds <n>        원고 하나에 허용하는 빌드 횟수(설정의 maxRounds, 기본 40)
paginate-help-4 =   --full                  캐시를 읽지 않고 다시 나눕니다
paginate-help-5 =   --ui-language en|ko     이 도구가 표시하는 글자의 언어(기본 en)
paginate-help-6 =   --json                  보고를 JSON으로 출력합니다
paginate-help-7 =   --jobs <n>              동시에 나누는 원고 수. 원고마다 빌드를 따로 둡니다(기본: 머신의 스레드 수, 최대 4)
paginate-converged = {flow}: {rounds}회 빌드로 {pages}쪽, {module}에 썼습니다
paginate-cached = {flow}: 캐시에서 {pages}쪽, {module}에 썼습니다
paginate-unconverged = {flow}: {rounds}회 빌드 후에도 수렴하지 않았습니다. {module}과 캐시는 그대로입니다
paginate-unsettled =   {page}쪽({slide}): {reason}: {excerpt}
paginate-reason-overflow = 상자를 {lines}줄 넘칩니다
paginate-reason-not-full = 다음 쪽의 첫 문단이 더 들어갈 수 있습니다
paginate-reason-too-long = 문단 하나가 상자를 {lines}줄 넘칩니다. 원고에서 문단을 나누십시오
paginate-reason-unmeasured = 이 쪽의 문단을 함께 놓고 아직 재지 않았습니다
paginate-cache-unwritten = typeslides paginate: 캐시를 쓰지 못했습니다: {reason}
paginate-error = typeslides paginate: {reason}
paginate-error-settings = {file}을 읽을 수 없습니다: {reason}
paginate-error-needs-deck = <deck-folder>가 필요합니다
paginate-error-unknown-option = 알 수 없는 옵션 `{option}`
paginate-error-rounds = --max-rounds는 0보다 큰 정수를 받습니다. `{value}`는 받지 않습니다
paginate-error-jobs = --jobs는 0보다 큰 정수를 받습니다. `{value}`는 받지 않습니다
paginate-error-language = --ui-language는 en이나 ko를 받습니다. `{value}`는 받지 않습니다
