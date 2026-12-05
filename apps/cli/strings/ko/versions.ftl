# `typeslides upgrade-components`와 `typeslides check-designs`가 사람에게 보이는 글. 한 줄에 메시지 하나이고 키는 바뀌지 않는다.
# 중괄호 값은 명령이 채운다. 영어 파일에 같은 키가 있다.
versions-help-upgrade-1 = typeslides upgrade-components <덱 폴더> [--component <이름>] [--check] [--ui-language en|ko] [--json]
versions-help-upgrade-2 = 덱이 쓰는 라이브러리 컴포넌트마다 새 버전이 있으면 그 버전으로 옮깁니다. 컴포넌트의 계약과 호출이 쓰는 디자인의 버전을 고정하고, 호출마다 버전 사이에 바뀐 속성 이름과 값을 옮기며, 버전이 없앤 속성은 손으로 고칠 곳으로 알리고 그대로 둡니다. 편집은 typeslides edit와 같은 검사를 거쳐 반영합니다.
versions-help-upgrade-3 =   --component <이름>  이 컴포넌트만 옮깁니다
versions-help-upgrade-4 =   --check              아무것도 쓰지 않고, 갱신할 것이 있으면 1로 끝납니다
versions-help-upgrade-5 =   --ui-language en|ko  이 도구의 글 언어, 기본은 en입니다
versions-help-upgrade-6 =   --json               답을 JSON으로 출력합니다
versions-help-designs-1 = typeslides check-designs <패키지 폴더> [--ui-language en|ko] [--json]
versions-help-designs-2 = 라이브러리 패키지(계약과 디자인 파일, 화면 문구)를 packages/library의 생성 단계와 같은 방식으로 읽고, 어긋난 검사마다 알립니다. 아무것도 쓰지 않습니다. 패키지 레코드와 맞지 않는 화면 문구는 library-text-missing 경고이고, 그 밖의 어긋남은 library-invalid입니다. 오류가 있으면 1로 끝납니다.
versions-help-designs-3 =   --ui-language en|ko  이 도구의 글 언어, 기본은 en입니다
versions-help-designs-4 =   --json               답을 JSON으로 출력합니다
versions-help-designs-5 = 패키지 폴더에는 package.json, components/, smartart.json이 있습니다.
versions-upgrade-contract = {component}: 계약 {from}에서 {to}로
versions-upgrade-imports = SlideGlance 패키지를 가져오는 import {count}개를 TypeSlides 패키지로 바꿉니다
versions-upgrade-design =   디자인 {design}: {from}에서 {to}로
versions-upgrade-change =   {change}
versions-upgrade-manual =   직접 고칠 곳: {element} {prop}: {reason}
versions-designs-expected =   기대: {expected}
versions-designs-summary = 오류 {errors}건, 경고 {warnings}건
versions-error-usage = typeslides {command}: {reason}
versions-error-needs-upgrade = <덱 폴더> [--component <이름>] [--check]가 필요합니다
versions-error-needs-designs = <패키지 폴더>가 필요합니다
versions-error-unknown-option = 알 수 없는 옵션 `{option}`
versions-error-needs-value = {option}에는 값이 필요합니다
versions-error-language = --ui-language는 en 또는 ko만 받습니다: `{value}`
versions-error = typeslides {command}: {reason}
