# 에이전트 작성 지원

LLM 에이전트와 사람이 TSX 덱을 쓰는 동안 받는 정보와, 작성 실수가 내보낸 PPTX에 이르지 않게 막는
제약과 검사를 정한다. 작성자는 쓸 수 있는 컴포넌트, 덱의 테마와 슬라이드 레이아웃, 방금 쓴 원문의
진단과 배치 결과를 알아야 한다. 이 정보는 모두 `typeslides-registry`와 `typeslides-doc`으로 계산하고,
언어 서버(language server), CLI, MCP가 같은 질의와 같은 응답 형식으로 돌려준다. 컴포넌트와 모델의
관계는 [components.md](components.md)를, 크레이트 구성은 [architecture.md](architecture.md)를, 가져온
PPTX를 작성 계층의 TSX로 바꾸는 방법은 [import-restructuring.md](import-restructuring.md)를 따른다.

## 원칙

- **판정은 registry 빌드가 한다.** CLI와 MCP 경로에서는 TypeScript 타입 검사기가 돌지 않는다. 타입은
  편집기에서 사람을 돕고 에이전트의 완성 목록을 좁히는 데 쓰고, 타입이 말하는 규칙은 모두 registry
  빌드에도 둔다. CLI, 언어 서버, MCP의 `apply_edit`은 모두 registry 빌드를 거친다.
- **필요한 만큼만 보여 준다.** 처음에는 짧은 작성 안내와 색인을 주고, 컴포넌트의 상세 카드와 예제는
  작성자가 요청할 때 준다. 타입 정의 전체를 에이전트의 컨텍스트에 넣지 않는다.
- **쓰임새로 찾는다.** 작성자는 「두 안을 나란히 비교」, 「수치 강조」 같은 쓰임새로 컴포넌트와 슬라이드
  패턴을 찾는다.
- **원천은 registry 하나다.** 타입 정의, 카탈로그, 작성 안내, 언어 서버의 완성 목록, JSON 스키마, MCP
  응답은 모두 registry의 컴포넌트 메타데이터에서 생성한다.
- **원문 구조에서 바로 알 수 있게 한다.** 캐럿이 놓인 JSX 요소의 부모가 정해지면 올 수 있는 자식이
  정해진다. 언어 서버는 그 목록을 캐럿 위치에서 제시한다.
- **결과는 숫자로, 오류는 고치는 방법과 함께 준다.** 배치 결과는 작성 단위와 줄 수로, 진단은 코드,
  원문 위치, 기대한 값, 수정안으로 준다. 그림은 숫자로 판단할 수 없을 때만 쓴다.
- **실수는 생기는 즉시 거부한다.** 에이전트의 편집이 새 오류나 작성 덱의 새 텍스트 넘침을 만들면 파일을
  쓰지 않고 진단과 수정안을 돌려준다. 그래서 에이전트는 다음 슬라이드를 쓰기 전에 실수를 고친다. 사람이
  편집기에서 쓴 원문의 넘침은 경고로 보인다.

## 빌더와 스킬의 경계

TypeSlides가 실행하거나 기계로 검사하는 것은 `typeslides-builder`에 둔다. 에이전트가 읽고 따르는
판단과 절차는 작성 스킬(authoring skill)로 이 저장소 밖에 둔다. 작성 스킬은 숫자를 빌더 질의로만 읽고,
자기 문턱을 두지 않는다.

- **컴포넌트 하나에 관한 안내는 빌더의 메타데이터다.** `ComponentMeta.guidance`(`Use` · `Instead`)는
  registry 레코드이고 상세 카드에 실린다. 여러 컴포넌트나 덱 전체에 걸친 안내(이 슬라이드의 역할을 어느
  장치가 맡는지, 이웃한 슬라이드의 구성을 어떻게 바꿀지)는 스킬이 담는다.
- **기계가 검사하는 규칙은 스킬이 설명하더라도 빌더의 것이다.** 코드, 문턱의 출처, 실수 모음 자료는
  빌더에 둔다. 스킬은 문턱 값을 다시 쓰지 않고 `describe_deck`의 덱 정책(「덱 정책」)에서 읽는다.
- **스킬이 정한 것은 빌더가 읽는 파일로 남긴다.** 계획은 계획 파일(「계획 파일」)에, 글자 크기 단계와
  간격 토큰은 덱 정책에 쓴다. 빌더는 그 파일을 검사하고 덱 맥락으로 돌려준다.

**빌더가 제공하는 것**

| 제공하는 것 | 질의와 결과물 | 스킬이 쓰는 곳 |
| --- | --- | --- |
| 색인과 상세 카드 | `search_components`, `get_component`. 카드의 `guidance` | 장치와 차트 고르기 |
| 슬라이드 패턴 | `search_patterns`. 찾는 말과 패턴 의도 태그(「슬라이드 패턴」) | 슬라이드의 역할에 맞는 패턴 고르기 |
| 덱 맥락 | `describe_deck`. 테마, 슬라이드 레이아웃과 수용량, 관례, 덱 정책, 계획과 그 검사 결과 | 문턱, 글자 크기 단계, 간격 토큰 읽기 |
| 검증 | `validate`. 진단 레코드 | 계획과 원문의 검사 결과 읽기 |
| 배치 보고 | `layout_report`. 상자, 줄, 넘침, 구조 지문, 구성 수, 렌더 사유 | 리듬 검토, 렌더할 슬라이드 고르기 |
| 편집 | `apply_edit`. 차이 보고, 진단과 수정안, `expect`로 고정한 내용의 검사 | 쓰기와 고치기 |
| 렌더 | `render`. 빌더가 공개한 조건(「렌더가 필요한 때」)을 배치 보고의 렌더 사유로 표시한다 | 렌더 전용 검토 |
| 계획 파일 검사 | 생성한 스키마 `catalog/plan.schema.json`, `plan-*` 진단 | 계획 파일 쓰기 |
| 가져오기 결과 | `typeslides import`의 재구성한 덱과 가져오기 보고, `typeslides import --template`의 템플릿 덱 | 다시 꾸미기와 템플릿 규범 추출 |

**스킬이 담는 것**

| 스킬이 담는 것 | 내용 | 빌더와 주고받는 것 |
| --- | --- | --- |
| 계획 절차 | 청중, 목적, 핵심 메시지를 정하고, 슬라이드마다 역할 → 구성 → 장치 순서로 정한다 | 계획 파일을 쓰고 `plan-*` 진단과 `describe_deck`의 계획을 읽는다 |
| 장치와 패턴 선택 | 슬라이드의 역할에서 장치와 패턴 의도를 고른다 | `search_patterns`의 `intent`, `search_components` |
| 관계 도식 판단 | 도형이 관계를 나타내야 하는 슬라이드인지, 관계가 순서 · 연결 · 상하 · 소속 · 대비 · 겹침 가운데 무엇인지 정한다 | 계획의 `relationships` → `search_components`(같은 관계를 둔 계약) → 관계 도식 컴포넌트의 props |
| 차트 선택 | 비교할 내용에서 차트 종류를 고르고, 관찰과 해석을 나눠 해설한다 | `search_components`(분류 차트), 카드의 `guidance`, `library-invalid` |
| 글자 크기 단계 | 본문 크기에 대한 역할별 비율을 고르고, 한 번만 쓰는 크기를 언제 역할로 올릴지 정한다 | 덱 정책 `typography.roles`를 쓰고 `size-unanchored`를 읽는다 |
| 덱 리듬 검토 | 슬라이드마다 리듬을 정하고, 반복이 의도한 연속인지 판단한다 | 계획의 `rhythm`, 배치 보고의 구조 지문, `repetition-run` · `rhythm-breathing-dense` |
| 렌더 전용 검토 | 그림 위 텍스트, 내용 없이 비어 있는 큰 영역, 덱이 정한 기준 위치, 경쟁하는 강조 색, 그림과 글의 관계를 렌더로 본다 | 배치 보고의 렌더 사유 → `render` |
| 다시 꾸미기(beautify) | 모든 문자열과 슬라이드 나눔을 유지한 채 슬라이드마다 패턴에서 다시 배치하고, 원래 덱의 처리 가운데 버릴 것을 정한다 | `typeslides import` → `apply_edit`의 `expect.content` |
| 템플릿 규범 추출 | 가져온 덱에서 관찰한 값을 다시 쓸 수 있는 규칙으로 바꾸고, 템플릿으로 남길 것과 예시로 남길 것을 나눈다 | `typeslides import --template`, `describe_deck`의 관례 |
| 동작 절제 | 애니메이션과 모핑을 방향 안내가 필요한 곳에만 쓴다 | `Animate`, `morph` prop, `morph-unpaired` |
| 작업 순서 | 새 슬라이드를 패턴에서 시작하고, 쓸 때마다 차이 보고를 읽고, 오류를 모두 고친 뒤 다음 슬라이드로 가고, 안전 수정안은 판단 없이 적용한다. 텍스트 상자에 `frame`을 주기보다 슬라이드 레이아웃의 개체 틀을 쓴다 | `apply_edit`, 「수정안의 등급」 |

장치 어휘, 패턴 의도 분류, 관계 도식의 등록 규칙은 ppt-master(MIT, `hugohe3/ppt-master`)의 분류를
참고해 이 설계의 말로 다시 썼고, 그 문장, 표, 코드, 수치를 옮기지 않는다.

## 컴포넌트 계층과 진입점

컴포넌트는 작성 · 기본 · 보존 계층으로 나누고, 계층마다 진입점을 따로 둔다.

| 계층 | 담는 컴포넌트 | 진입점 |
| --- | --- | --- |
| 작성 | 슬라이드 구조, 배치(`Box`와 그리드), 텍스트, 목록, 표, 차트, 미디어, 도형, 애니메이션의 라이브러리 컴포넌트와 `Slide` · `Shape` · `P` · `R` 같은 자주 쓰는 기본 컴포넌트 | `@typeslides/components` |
| 기본 | 모델 요소마다 하나인 기본 컴포넌트. 도형, 텍스트, 차트, 표, 타이밍, 미디어 같은 모델 영역별 하위 경로로 묶는다 | `@typeslides/components/primitives/<영역>` |
| 보존 | `Preserved`, `AlternateContent`처럼 가져온 PPTX를 그대로 다시 쓰기 위한 컴포넌트 | `@typeslides/components/preserved` |

작성 계층은 기존 라이브러리 컴포넌트와 슬라이드 패턴에서 시작하고, 작성 평가의 코드별 진단과 라이브러리
사용 비율을 보고 넓힌다. 기본 계층과 보존 계층은 모델 전체를 표현하는 완전성 검사의 대상이다. 계층을 나눠도 표현할 수 있는
범위는 줄지 않는다. 타입 선언도 진입점마다 나눈다(`index.d.ts`, `primitives/<영역>.d.ts`,
`preserved.d.ts`). 주 진입점은 작성 계층만 내보내므로 TypeScript 자동 import는 작성 계층 이름을 먼저
제시한다.

기본 계층의 영역은 `slide` · `shape` · `drawing` · `text` · `table` · `theme` · `timing` · `media` ·
`chart` · `diagram` · `math` · `revision`이다. 차트, SmartArt, 수식, 변경 추적의 네임스페이스는 네임스페이스
단위로 한 영역에 들어가고, DrawingML과 PresentationML의 타입은 타입 이름으로 나눈다(`meta/primitives.rs`의
표). 작성 계층이 다시 내보내는 기본 컴포넌트는 `P` · `R` · `Br` · `Field` · `Shape` · `Group` · `Picture` ·
`Connector` · `GraphicFrame` · `Table` · `TableColumn` · `TableRow` · `TableCell`이고, 이 컴포넌트는 자기
영역의 진입점에서도 파일 단위 타입으로 내보낸다. 모델에서 바로 출력한 TSX는 파일 단위 숫자를 쓰므로, TSX
출력기는 모델 타입을 쓰는 컴포넌트를 영역의 진입점에서 import한다. `Chart` · `ExtendedChart` · `Diagram`은
기본 계층(`chart`, `diagram`)이고, `LegacyComment` · `AlternateContent` · `Choice` · `Fallback` ·
`Preserved`는 보존 계층이다.

**라이브러리 컴포넌트는 registry가 정의한다.** registry는 라이브러리 컴포넌트마다 이름, props(타입,
단위, 범위, 기본값, 설명), 받을 수 있는 자식, 디자인을 한 항목으로 둔다. 계약과 디자인은 `packages/library`의 파일에서
생성하고, 내장 디자인은 Rust로 쓴 전개 함수다([component-model.md](component-model.md) 「라이브러리 패키지」). JSX 런타임은
라이브러리 컴포넌트를 등록된 요소(`{ $$tc: "element", type: "BulletList", props, source }`)로 내보내고,
registry가 빌드 중에 `expand(component, design, version, props) -> Node`로 기본 컴포넌트 트리로 전개한다. 그래서 라이브러리
prop의 오류는 작성자가 쓴 컴포넌트 이름과 원문 위치로 보고된다. 전개 함수는 호출의 props와, 텍스트 색을 채우기에 맞춰
고르는 관계 도식에 한해 호출이 놓인 슬라이드의 팔레트(슬라이드에 적용되는 테마 색과 색 대응)만 읽는 순수 함수다. 팔레트를
읽은 전개는 읽은 사실을 기록하고, 직전 빌드의 전개는 팔레트가 같을 때만 다시 쓴다. 팔레트 없이 부르는 `expand`와
`raise`는 텍스트 색에 `bg1`을 쓴다. TSX로 쓴 디자인은 덱을 평가할 때 함수 컴포넌트로 실행하고, 같은 이유로 그 디자인의
오류도 호출부의 컴포넌트 이름과 원문 위치로 보고된다. 같은 항목에서 `.d.ts` 선언, 상세 카드, JSON 스키마, prop 검증을 만든다.

**라이브러리 전개는 잔여 props를 깊게 병합한다.** 라이브러리 컴포넌트의 `shape`에 전개 결과의 스키마
prop을 주면(잔여 props(residue)), 전개는 그 값을 자기가 쓴 값 위에 깊게 병합하고 `null`은 그 값을 지운다.
잔여 props는 전개 결과와 다른 부분만 담는다.

**`Registry::raise(node) -> Option<Node>`는 전개의 역방향이다.** 기본 컴포넌트 트리에서 라이브러리
호출과 잔여 props를 제안하고, `expand(raise(n))`이 정규화 뒤 `n`과 같을 때만 제안을 돌려준다. 정규화는
양쪽에 편의 prop 전개를 적용하는 것이다. 언어 서버의 라이브러리 형식 수정안과 가져오기의 재작성이 같은
함수를 쓴다([import-restructuring.md](import-restructuring.md) 「재작성」).

## 컴포넌트 메타데이터

registry는 컴포넌트마다 메타데이터 레코드(`ComponentMeta`) 하나를 둔다. 레코드는 그 컴포넌트를
구현한 코드 옆에 Rust `const` 표로 두고, 영역별 모듈(`meta/structure.rs`, `meta/library.rs`,
`meta/primitives.rs`)로 나눈다. 모델 타입의 derive 속성에 두지 않는 이유는, registry에 속한 작성 설명과 분류가
모델 계층에 들어가기 때문이다. 데이터 파일(TOML, JSON)에 두지 않는 이유는, 이름 오류를 실행
중에야 찾을 수 있고 wasm으로 빌드하는 크레이트에 파서가 필요하기 때문이다. `const` 표는 필드가 틀리면
컴파일되지 않고, 이름은 `ALIASES`와 같은 방식의 시험으로 확인한다.

| 필드 | 내용 |
| --- | --- |
| `name` | 컴포넌트 이름 |
| `tier` | `Authoring` · `Primitive` · `Preserved` |
| `category` | 색인과 완성 목록을 묶는 분류: 구조, 배치, 텍스트, 목록, 표, 차트, 미디어, 도형, 애니메이션, 메모, 다이어그램, 보존 |
| `area` | 모델 타입을 쓰는 컴포넌트의 `primitives/<영역>` 하위 경로. 작성 계층으로도 내보내는 기본 컴포넌트에도 있고, 구조 컴포넌트와 라이브러리 컴포넌트에는 없음 |
| `summary` | 이 컴포넌트가 하는 일 한 줄(한 줄 설명) |
| `contract` | 컴포넌트 태그가 가리키는 계약([component-model.md](component-model.md) 「registry 레코드」) |
| `alias_of` | 별칭 태그가 고정한 컴포넌트와 디자인 |
| `guidance` | 이 컴포넌트를 고를 때(`Use`)와, 다른 컴포넌트를 골라야 할 때와 그 컴포넌트(`Instead`) |
| `children` | 자식 규칙(`ChildRule`) |
| `props` | prop 목록의 원천(`PropSource`) |
| `layout` | 함께 받는 배치 props: 없음, 항목(`LayoutItemProps`), 컨테이너(`LayoutContainerProps`), 둘 다(`Box`) |
| `expands_to` | 라이브러리 컴포넌트가 전개되는 컴포넌트. 자식 규칙과 `raise`가 읽는다 |
| `fixes` | 라이브러리 컴포넌트가 전개 결과에 고정하는 값(`placeholder.type = "title"`). `raise`가 이 값으로 후보를 찾고, 나머지는 잔여 props가 된다 |
| `examples` | `catalog/examples/<이름>.tsx`의 예제 파일 |
| `related` | 함께 쓰거나 대신 쓰는 컴포넌트 |

**자식 규칙(`ChildRule`)**

| 형식 | 받는 자식 |
| --- | --- |
| `Schema(복합 타입)` | 요소 writer가 그 복합 타입에 받는 컴포넌트 전부: `targets_for`가 받는 컴포넌트, `CHILD_WRAPS`가 감싸 모으는 컴포넌트(`Shape`와 `TableCell` 아래의 `P`, `GraphicFrame` 아래의 `Table`, `Table` 아래의 `TableColumn`), 도형 트리 타입이면 `Box`와 그래픽 프레임으로 올리는 `Chart` · `ExtendedChart` · `SmartArt` · `Diagram`, 그리고 어떤 부모에도 올 수 있는 `Preserved`와 분기가 채울 필드가 있는 부모의 `AlternateContent` |
| `Slots(슬롯 목록)` | 선언한 슬롯. 슬롯마다 받는 것(`Accept`: 이름으로 정한 컴포넌트와 그 컴포넌트로 전개되는 라이브러리 컴포넌트, 복합 타입의 필드를 채우는 자식, 모든 도형 트리 요소, 효과, 텍스트), 최소 개수, 최대 개수, 설명을 둔다 |
| `Text` | 텍스트만 |
| `None` | 자식 없음 |

**prop 메타데이터(`PropMeta`)**: 이름, TypeScript 타입(`TsType`: 이름, 리터럴 합집합, 배열, 객체,
합집합), 묶음(`Required` · `Common` · `Advanced`), 단위(길이, 글자 크기, 퍼센트, 각도, 초, 개수), 범위,
기본값, 덱 값의 출처(`DeckValues`: 슬라이드 레이아웃 아이디, 개체 틀 종류, 개체 틀 `idx`, 도형 키,
슬라이드 키, 테마 색, 글꼴 이름), 설명. 기본값은 라이브러리 컴포넌트가 prop이 없을 때 적용하는 값이고
XSD 기본값이 아니다([components.md](components.md) 「작성 값과 상속」). prop 목록의 원천은 복합 타입의
스키마 대응과 그 편의 prop(`Schema`), 선언 목록(`Declared`), 선언 목록과 스키마 타입의 props에서 일부를
뺀 것(`DeclaredOver`) 가운데 하나다.

| 필드 | 작성 계층 | 기본 계층 | 보존 계층 |
| --- | --- | --- | --- |
| `tier`, `category`, `area` | 있음 | 있음(`area`는 네임스페이스와 주요 영역 표에서) | 있음 |
| `summary` | 손으로 쓴다 | 스키마 행에서 생성하고 손으로 쓴 덮어쓰기 표를 둔다 | 생성 |
| `guidance`, `examples`, `related` | 손으로 쓴다(필수) | 선택 | 없음 |
| `children` | `Slots` 또는 `None`. 다시 내보내는 기본 컴포넌트는 `Schema` | `Schema` | `Schema` |
| `props` | `Declared` 또는 `DeclaredOver`. 다시 내보내는 기본 컴포넌트는 `Schema` | `Schema` | `Schema` |

텍스트를 받는 라이브러리 컴포넌트(`Title`, `TextBox` 등)는 텍스트와 런을 문단 하나로 감싸고, `Shape`는
텍스트를 받지 않는다. 그래서 이 컴포넌트의 자식 규칙은 텍스트, `P`, `R`, `Br`, `Field`를 받는 슬롯 하나를
둔 `Slots`다.

메타데이터의 설명 문장은 영어로 쓴다. 읽는 쪽이 에이전트이고, 앱의 UI 언어와 관계없이 같은 글을 읽어야 에이전트가 같은
컴포넌트를 고르기 때문이다. 앱이 사람에게 보이는 이름표와 설명은 라이브러리 패키지가 언어마다 화면 문구로 둔다
([component-model.md](component-model.md) 「화면 문구」). 설계의 설명은 이 문서와 [components.md](components.md)가 한국어로 둔다. 예제는 `.tsx` 파일이므로 `tsc`가 타입을 검사하고 예제
빌드 시험이 덱처럼 내보낸다.

**빌더의 자식 처리도 같은 표를 읽는다.** 구조 컴포넌트(`Slide`, `Presentation` 등)의 자식 처리는
`children_of(컴포넌트)`의 슬롯을 차례로 보고, 슬롯마다 그 자식을 처리할 함수를 호출한다. 어떤 슬롯도 받지
않는 자식과 슬롯의 최대 개수를 넘는 자식은 그 부모 이름으로 `child-not-allowed`를 보고한다. 그래서 언어 서버의 자식 목록과 빌드가
받는 자식은 구조 컴포넌트에서는 같은 표로, 스키마 컴포넌트에서는 같은 코드(`targets_for`)로 일치한다.

### 생성 결과

| 결과 | 생성 | 쓰는 곳 |
| --- | --- | --- |
| `index.d.ts`(작성 계층), `primitives/<영역>.d.ts`, `preserved.d.ts`, `schema.d.ts`(모든 props 인터페이스와 공용 타입) | 레코드에서 `emit`이 생성 | tsserver, `tsc` |
| `components.js`(작성 계층), `primitives/<영역>.js`, `preserved.js`, `registered.js`(JSX 런타임이 받는 이름 전부) | `emit` | JSX 런타임 |
| `catalog/index.json`, `catalog/cards.json`, `catalog/card-details.json` | `emit` | `typeslides catalog`, MCP, 작성 안내 |
| `packages/library/catalog/components.json`, `packages/library/catalog/patterns.json` | `typeslides-lang`이 디자인마다 그린 트리로 `facets`를 계산하고 `typeslides-lsp`의 예제가 생성(`cargo run -p typeslides-lsp --example generate`) | `typeslides catalog`, MCP, 편집기 갤러리 |
| `child-rules.json` | `emit` | 시험, 선택 사항인 tsserver 플러그인 |
| `catalog/plan.schema.json` | `emit`이 계획 파일 타입에서 생성 | 계획 파일 검사, 계획 파일을 쓰는 스킬 |
| `catalog/config.schema.json`, `catalog/glossary.schema.json`, `catalog/variant.schema.json`, `catalog/batch.schema.json` | `emit`이 덱 설정, 덱 용어집, 변형 파일, 일괄 생성 설정의 타입에서 생성 | 각 파일의 검사, 그 파일을 쓰는 도구와 스킬([deck-inputs.md](deck-inputs.md)) |
| 작성 안내(authoring guide, `catalog/guide.md`) | `emit` | 에이전트의 첫 컨텍스트 |
| `Registry::meta(name)`, `children_of`, `expand`, `raise` | registry API | `typeslides-lang`(JSON을 거치지 않는다) |

파일은 `cargo run -p typeslides-registry --example generate`로 다시 만들고, 커밋된 파일이 생성 결과와
다르면 시험이 실패한다.

## 타입의 검사 범위

**타입은 요소 하나만 보고 정할 수 있는 성질을 모두 담는다.** 태그가 컴포넌트인지, prop 이름과 필수
prop, 열거값, 단위 문법, 테마 색 이름, 프리셋 도형 이름과 그 조정값 이름, 요소가 자식으로 요소를
받는지 텍스트를 받는지 아무것도 받지 않는지가 여기에 속한다. 생성하는 타입은 다음과 같다.

- **프리셋 도형**: `Geometry`는 프리셋마다 한 줄인 합집합이다(`"roundRect" | { preset: "roundRect";
  adjust?: { adj?: number | string } } | …`). 프리셋은 187개, 조정값 이름은 모델의 프리셋 정의
  (`preset_names()`, `preset(name).adjusts()`)에서 읽는다. 합집합은 선언 파일을 약 18KB 늘리고, `tsc`는
  틀린 조정값 이름과 프리셋 오타를 가장 가까운 이름과 함께 보고한다. `Line.dash`
  (`a:ST_PresetLineDashVal`)와 `pattern.preset`(`a:ST_PresetPatternVal`)도 열거값의 합집합이다.
- **스키마보다 좁은 속성 타입**: 스키마는 문자열로 두지만 쓰기 단계가 일부 값만 받는 속성은
  registry의 좁힘 표(`emit/narrowed.rs`)에 복합 타입, 속성 이름, 받는 값의 목록을 한 행으로 등록한다.
  `schema.d.ts`는 이 속성을 `U extends "file" ? string : <값의 합집합>`으로 생성한다. 작성 계층 타입과
  상세 카드는 목록의 값만 받는다. 기본 계층과 보존 계층 타입(`"file"`)은 스키마의 `string`을 그대로
  받아 파일에서 읽은 값을 담고, 모델도 스키마의 타입을 유지한다.
  `p15:CT_PresetTransition@prst`는 쓰기 단계가 거부하는 목록(`transition.rs`의 `PRESETS`)과 같은
  프리셋 12개를 받는다. 타입과 쓰기 단계의 거부 조건이 한 목록을 읽으므로 둘은 어긋나지 않고, `tsc`
  시험은 목록 밖의 프리셋을 거부하는지와 파일 단위 타입이 임의의 문자열을 받는지를 확인한다.
- **자식의 형태**: 스키마 대응에서 `children` 타입을 정한다.

  | 타입에 있는 것 | `children` 타입 |
  | --- | --- |
  | 요소 타입인 자식 필드, 텍스트 필드, 텍스트 슬롯이 모두 없음 | `children?: never` |
  | 텍스트 필드나 텍스트 슬롯만 있음 | `children?: TypeSlidesText`(`string \| number \| readonly TypeSlidesText[]`) |
  | 요소 타입인 필드만 있음 | `children?: TypeSlidesElements`(요소, 배열, `null`, `false`. 맨 텍스트는 없음) |
  | 둘 다 있음 | `children?: TypeSlidesNode` |

  판정은 언어 서버의 자식 규칙과 같은 받는 집합으로 한다. 어떤 부모에도 올 수 있는 `Preserved`와
  `AlternateContent`는 이 판정에 넣지 않는다. `R`은 `rPr`이 요소 타입이므로
  `TypeSlidesNode`로 남고, `<R><TextCharacterProperties .../>12%</R>`을 받는다.
- **단위**: 작성 계층 타입에서 길이, 글자 크기, 각도, 퍼센트는 단위 문자열만 받는다(`"24pt"`,
  `"10cm"`). 맨 숫자는 작성 계층 타입에 없다. 맨 숫자는 파일 단위(EMU, 100분의 1포인트)로 읽혀
  `size={24}`가 0.24포인트가 되기 때문이다. 기본 계층과 보존 계층의 타입은 파일 단위 숫자를 그대로
  받는다. 두 계층이 같은 props 인터페이스를 쓰도록 `schema.d.ts`의 인터페이스는 단위 방식
  `U extends UnitMode`(`"authored"` · `"file"`)를 받는다. 주 진입점은 기본값 `"authored"`를 쓰고, 영역
  진입점과 보존 진입점은 `"file"`을 쓴다.
- **작성 계층 props**: 라이브러리 컴포넌트의 props는 레코드의 선언 목록에서 생성하고, 나머지 스키마
  값은 타입이 있는 `shape?` 한 prop으로 받는다. `shape`의 타입은 전개 결과 루트의 스키마 props를 잔여
  props로 받는 `Residue<…>`이다. 텍스트 도형은 `Residue<ShapeProps>`, 차트는
  `Residue<CChartSpaceProps>`, `DataTable`은 `Residue<GraphicFrameProps>`를 쓴다. 스키마 props
  타입(`ShapeProps`)에서 파생하면 타입이 참조하는 선언이 선언 파일의 90%에 이르러, `<Title `의 완성
  목록과 설명에 `nvSpPr`, `spPr`, `extLst` 같은 스키마 전체가 나오기 때문이다. 선언 목록에 없는 prop은
  배치 props를 빼고 `prop-unknown`으로 거부하고, 배치 props는 전개 결과의 루트로 그대로 넘긴다. 런 하나로 전개하는
  `Footnote`와 `SlideRef`는 `shape` 대신 런(`R`)의 props를 `R`과 같은 이름으로 받는다. 두 컴포넌트가 쓰는 글자(`t`)와
  하이퍼링크(`href`)는 받지 않는다.
- **설명 주석**: 생성한 선언마다 레코드의 한 줄 설명, 쓰는 상황, 단위, 범위, 기본값을 JSDoc으로 쓰고 XML 행
  (속성은 `` `a:CT_TextParagraphProperties@marL` ``, 요소는 `` `a:CT_TextParagraphProperties/a:lnSpc` ``)을
  마지막 줄에 둔다. tsserver가 이 주석을 설명과 완성 상세에
  표시하므로 `typeslides lsp`는 prop 설명을 따로 만들지 않는다.
- **덱별 선언**: `typeslides types <덱>`이 마지막 빌드에서 `<덱>/.typeslides/deck.d.ts`를 쓰고, 이 파일은 덱
  폴더에 커밋해 CI의 `tsc`가 슬라이드 레이아웃 아이디를 본다.
  `@typeslides/components`의 `DeckLayouts` 인터페이스를 덱의 슬라이드 레이아웃 아이디로 확장해
  `Slide.layout`을 그 아이디로 좁힌다. `DeckColors` 인터페이스는 마스터 테마의 색 구성표가 정한 색과
  마스터 색 대응이 정한 배경 · 텍스트 색(`bg1` · `tx1` · `bg2` · `tx2`)으로 `SchemeColor`를 좁히므로,
  슬라이드에서 `phClr`을 쓸 수 없다. `index.d.ts`는 빈 `DeckLayouts`와 `DeckColors`를 선언하고, 파일이
  없으면 `layout`은 `string`이다. 덱 폴더 읽기는 점으로 시작하는 항목 가운데 덱 설정 파일과 계획 파일만
  읽으므로 이 파일은 덱에 들어가지 않는다. `tsconfig.json`의 `include` 패턴도 점으로 시작하는 폴더를 건너뛰므로 덱의 `tsconfig.json`은
  `files`에 `.typeslides/deck.d.ts`를 적는다. 언어 서버는 이 파일이 마지막 마스터나 슬라이드
  레이아웃 변경보다 오래되면 `deck-types-stale`을 보고한다.

## 언어 서버와 registry의 검사 범위

**문맥에 따라 정해지는 규칙은 타입으로 표현할 수 없다.** 다음 성질 때문이다.

- JSX 식의 타입은 컴포넌트가 무엇을 돌려주든 늘 `JSX.Element`다. `JSX.ElementType`은 태그로 올 수 있는
  것만 제한한다. 그래서 부모가 요소 자식의 컴포넌트 종류를 제한할 수 없고, 반환 타입에 표시를 달거나
  `children`을 판별 합집합으로 써도 유효한 트리까지 거부된다. 부모별 자식 규칙과 형제 사이의 개수
  규칙은 언어 서버와 registry가 검사한다.
- `<Placeholder>`나 `<Animate>`는 자신을 감싼 `Slide`를 알지 못한다. 개체 틀의 `type`과 `idx`를 슬라이드
  레이아웃별 합집합으로, 도형 키를 파트별 합집합으로 만들면 다른 슬라이드의 값까지 받는다. 개체 틀
  짝과 키 참조는 언어 서버의 완성과 registry 진단으로만 다룬다.
- 템플릿 리터럴 타입은 JavaScript 숫자 문법으로 단위 문자열을 판정한다(`"1e2cm"`, `" 1cm"`, `"1 cm"`을
  `` `${number}cm` ``로 받는다). 작성자와 에이전트가 쓰는 문법이 이것이므로 단위 파서도 JavaScript 숫자
  문법을 받는다. 단위 차분 시험이 두 쪽을 같게 유지하고, 남는 차이는 그 시험에 결정으로 적는다.
- 값의 범위(글자 크기, 음수 크기, 퍼센트와 각도의 상한)는 타입으로 쓸 수 없다. registry가 스키마 대응
  표에 실은 XSD 제한(`minInclusive`, `maxInclusive`)으로 검사한다.
- 넘침, 겹침, 슬라이드 밖으로 나감, 글꼴 대체, 상속한 값은 빌드해야 알 수 있다.

## 진단

### 진단 레코드

진단(diagnostic)은 registry에 둔 레코드 하나이고 `typeslides-doc`이 다시 내보낸다. 원문 변환, JSX
런타임, registry, 린트, 배치가 모두 이 레코드를 만든다. CLI, 언어 서버, MCP는 같은 레코드를 직렬화하고,
언어 서버는 레코드를 LSP `Diagnostic`과 `CodeAction`으로 변환할 뿐 필드를 더하지 않는다.

| 필드 | 내용 |
| --- | --- |
| `code` | 닫힌 열거형. 전송할 때는 케밥 표기 문자열이다 |
| `family` | 코드의 분류: `layout`, `style`, `composition`, `accessibility`, `terms`, `plan`, `data`, `structure`, `variants`, `library`, `source`. 코드마다 「코드 목록」의 분류 열이 정한다. 읽는 쪽이 진단을 묶는 데 쓴다([deck-inputs.md](deck-inputs.md) 「증분 검토」) |
| `severity` | `Error` · `Warning` · `Info` |
| `source` | 파일, 시작 줄과 열, 끝 줄과 열. 열은 UTF-16 코드 단위다 |
| `call_stack` | 함수 컴포넌트의 호출 위치 목록, 안쪽부터. 열 번 쓴 컴포넌트 안의 진단은 열 개의 진단이 되고, 언어 서버는 정의를 주 범위로, 호출 위치를 관련 정보로 보인다 |
| `element` | JSX 요소 경로, 키, 컴포넌트 이름. 요소 경로는 평가한 트리의 루트부터 단계마다 컴포넌트 이름과, 명시적 키가 있으면 따옴표로 감싼 키를, 없으면 형제 요소 사이 순번(0부터, 텍스트 자식은 세지 않는다)을 적고 `/`로 잇는 문자열이다(`Presentation[0]/Section[2]/Slide["plan"]/TextBox[1]`). 라이브러리 컴포넌트가 전개한 요소는 호출한 요소의 경로를 쓴다 |
| `prop` | 해당 prop 이름. 없을 수 있다 |
| `message` | 코드별 템플릿으로 만든 영어 문장. 앱은 이 문장을 사람에게 보이지 않고, `code`와 `prop` · `expected` · `actual`로 UI 언어의 문장을 만든다 |
| `expected` | 표시용 기대 값 목록(허용 값, 단위, 키, 자식) |
| `expected_range` | 범위 기대 값(최솟값, 최댓값, 단위). `value-range`와 `layout-overflow`의 수정안 입력이고 언어 서버는 쓰지 않는다 |
| `actual` | 실제로 쓴 값 |
| `measured` | `layout-` 진단의 측정 근거. `Faces`(덱과 앱 글꼴로 측정)이거나 `Estimate`(글꼴 파일 없이 추정)이다. 다른 진단에는 없다 |
| `overflow` | `layout-overflow`에서 글의 높이가 상자를 넘는 길이(EMU). 다른 진단에는 없다 |
| `fixes` | 수정안 목록. 수정안은 종류(`kind`), 그 종류의 문구에 들어갈 값(`args`), 제목(`title`), 원문 편집 목록, 적용 가능성(`MachineApplicable` · `MaybeIncorrect`)이다. 종류는 진단 코드처럼 닫힌 목록의 kebab-case 식별자이고(공유 종류와 제품이 더하는 종류), 값은 원문에 쓴 그대로의 텍스트(prop 이름, 값, 경로)다. `title`은 종류의 영어 문구에 값을 채운 파생 값이다. 앱, 언어 서버, `--ui-language`를 받는 CLI의 글자 출력은 `title`을 보이지 않고 `kind`와 `args`로 보이는 언어의 문구를 만든다 |

코드마다 정적 표시 `type_expressible`을 둔다. TypeScript가 tsserver를 쓰는 편집기에서 같은 실수를 이미
보고하는 코드가 참이다. 언어 서버는 클라이언트 설정 `typeslides.reportTypeExpressible`이 참일 때만 이
코드를 보낸다. VS Code 확장의 기본값은 거짓이라 편집기에서는 tsserver와 겹치는 진단을 숨긴다. CLI와 MCP는
타입 검사기가 돌지 않으므로 늘 보낸다.

**JSX 런타임과 라이브러리의 오류는 던지지 않고 모은다.** 런타임은 잘못된 요소 대신 오류 요소
(`{ $$tc: "error", code, message, source }`)를 두고 평가를 계속하며, registry가 이를 진단으로 바꾼다.
그래서 한 번의 실행이 모든 실수를 보고한다. 모듈 해석 실패와 엔진 한도처럼 계속할 트리가 없는 오류만
던진다.

**출처(provenance)는 끝 위치와 호출 경로를 함께 기록한다.** `Source`는 `{ file, line, column, end_line,
end_column }`이고, `jsxDEV`는 노드에 함수 컴포넌트 호출의 위치(`call_stack`, 안쪽부터)와 `map` 콜백의
항목 인덱스(`map_items`)를 남긴다([architecture.md](architecture.md) 「저작」). 원문 변환 오류와 JSX 런타임은 `typecore-author`의 같은 위치 함수로 UTF-16 열과 바이트
오프셋을 계산한다.

### 수정안의 등급

| 등급 | 적용 가능성 | 적용 방식 | 조건 |
| --- | --- | --- | --- |
| 안전 | 수정안 하나, `MachineApplicable` | `apply_edit`과 `typeslides check --fix`가 묻지 않고 적용한다 | 다시 빌드한 모델이 코드가 선언한 필드에서만 다르고 새 진단이 없다 |
| 제안 | 수정안 하나, `MaybeIncorrect` | 작성자가 정한다 | 모델이 코드가 말하는 필드에서만 바뀐다 |
| 선택 | 수정안 여럿, 각각 `MaybeIncorrect` | 작성자가 하나를 고른다 | |

안전 수정안의 판정은 `same_deck(a, b, Tier::Field(paths))`로 한다
([import-restructuring.md](import-restructuring.md) 「같음의 등급」). 안전 코드는 자신이 바꾸는 모델 필드
경로 집합을 진단 요소 아래의 상대 경로로 정적으로 선언하고, 판정이 요소의 키 기반 경로
(`slide:<키>/shape:<키>`)를 앞에 붙인다. 다시 빌드한 모델의 모든 차이가 그 경로 안에 있을 때만 통과한다.
선언한 경로가 없는 코드는 모델을 바꾸지 않는 코드라서 요소를 찾지 않고 두 모델 전체를 비교하며,
차이가 하나라도 있으면 통과하지 않는다.
다른 차이가 있거나 새 진단이 생기면 그 수정안은 적용 시점(`typeslides check --fix`, `apply_edit`)에
`MaybeIncorrect`로 보고한다(「편집 검사」).

| 코드 | 수정안 | 선언한 경로 |
| --- | --- | --- |
| `override-redundant` | `frame` 지우기 | `spPr/xfrm` |
| `override-redundant` | `size` 지우기 | `txBody` |
| `hex-theme` | 색이 같은 테마 슬롯이 하나일 때 `{ scheme: <슬롯> }` | `**/srgbClr`, `**/schemeClr` |
| `import-renamed` | 이전 패키지 이름을 지금 이름으로 바꾸기 | 없음. 진단 요소 없이 두 모델 전체를 비교한다 |

prop 단위 수정안은 진단의 원문 위치에서 요소를 다시 읽어(`element_at`) 그 prop의 특성이나 리터럴 범위로
만든다. `prop-unknown`은 가까운 prop 이름마다 이름 바꾸기(선택), `unit-missing`은 덱의 작성 단위나 그 값
종류의 단위를 붙인 문자열(제안), `value-range`는 범위의 경계로 자르기(제안)다. 요소가 그 prop이나 리터럴을
직접 쓰지 않으면(계산한 값, 함수 컴포넌트를 거친 값) 수정안을 붙이지 않는다.

### 코드 목록

| 코드 | 심각도 | 분류 | 뜻 | 수정안과 적용 가능성 | `type_expressible` |
| --- | --- | --- | --- | --- | --- |
| `syntax` | 오류 | `source` | JSX나 TypeScript 문법 오류 | 없음 | 아니요 |
| `module-unresolved` | 오류 | `source` | import할 수 없는 모듈 | 가져올 수 있는 진입점 중 선택 | 아니요 |
| `component-unknown` | 오류 | `source` | 등록되지 않은 컴포넌트 | 가까운 이름 중 선택 | 아니요 |
| `prop-unknown` | 오류 | `source` | 컴포넌트에 없는 prop | 가까운 prop 이름 중 선택 | 예 |
| `prop-conflict` | 오류 | `source` | 편의 prop과 스키마 prop이 같은 값을 씀 | 편의 prop을 남김, 안전 | 아니요 |
| `value-invalid` | 오류 | `source` | prop 값의 형태가 맞지 않음(객체를 받는 prop에 문자열, 목록을 받는 prop에 단일 값, 참 · 거짓을 받는 prop에 다른 값). 도형 번호로 읽히는 `key`도 여기에 속한다 | 없음 | 예 |
| `child-not-allowed` | 오류 | `source` | 부모가 받지 않는 자식 | 부모가 받고 그 자식을 받는 작성 계층 컴포넌트로 감싸기. 후보가 하나면 제안, 여럿이면 후보마다 하나인 선택 | 아니요 |
| `child-ambiguous` | 오류 | `source` | 자식이 채울 필드를 하나로 정할 수 없음 | 채울 수 있는 필드 중 선택 | 아니요 |
| `child-count` | 오류 | `source` | 하나만 받는 필드에 둘 이상, 슬롯의 최소 개수에 못 미치는 자식(마스터가 없는 프레젠테이션) | 없음 | 아니요 |
| `text-not-allowed` | 오류 | `source` | 텍스트를 받지 않는 컴포넌트에 텍스트 | 이 위치에서 텍스트를 받는 컴포넌트 중 선택 | 예 |
| `unit-missing` | 오류(작성 프로파일) | `source` | 단위가 있는 prop에 `0`이 아닌 맨 숫자. 맨 숫자는 파일 단위(EMU, 100분의 1포인트)로 읽힌다 | 단위 붙이기, 제안 | 예 |
| `unit-invalid` | 오류 | `source` | 받지 않는 단위 문자열(`"12px"`). prop 이름과 받는 단위를 보인다 | 후보가 하나면 안전 | 예 |
| `value-range` | 오류. 슬라이드에 없는 클릭 단계를 쓴 `Sound`의 `start`는 경고 | `source` | XSD 범위를 벗어난 값, 만들 수 있는 클릭 단계보다 큰 `Sound`의 `start.step`([playback.md](playback.md) 「소리」) | 범위 안으로 자르기, 제안 | 아니요 |
| `enum-invalid` | 오류 | `source` | 스키마의 열거에 없는 값(프리셋 도형, `Line.dash`, 무늬 포함). 가져온 모듈의 값은 다른 프로그램이 쓴 그대로 두고 거부하지 않는다 | 열거값 중 선택 | 예 |
| `colour-invalid` | 오류 | `source` | `#RRGGBB`가 아닌 색 | 없음 | 아니요 |
| `required-missing` | 오류 | `source` | 기본값이 없는 필수 prop이 빠짐 | registry 기본값 채우기, 제안 | 예 |
| `adjust-partial` | 오류 | `source` | 스키마 `avLst`가 프리셋 조정값의 앞부분만 줌 | 프리셋 기본값으로 나머지를 표준 순서대로 채움, 안전 | 아니요 |
| `adjust-unknown` | 오류 | `source` | 프리셋이 받지 않는 조정값 이름 | 그 프리셋의 조정값 이름 중 선택 | 예 |
| `layout-unknown` | 오류 | `source` | 덱에 없는 슬라이드 레이아웃 아이디 | 덱의 슬라이드 레이아웃 아이디 중 선택 | 아니요 |
| `placeholder-unpaired` | 경고 | `source` | 슬라이드 레이아웃에 짝이 없는 개체 틀 `type`과 `idx` | 가장 가까운 개체 틀, 제안 | 아니요 |
| `key-duplicate` | 오류 | `source` | 한 파트에서 같은 키를 쓴 두 요소, 한 덱에서 같은 키를 쓴 두 슬라이드, 한 덱에서 같은 `key`를 쓴 두 마스터, 한 마스터에서 같은 `key`를 쓴 두 슬라이드 레이아웃. 대체 내용의 두 분기에 놓인 같은 요소는 한 요소로 본다. 슬라이드 레이아웃의 `id` 중복도 이 코드다 | 키 바꾸기, 제안 | 아니요 |
| `reference-dangling` | 오류 | `source` | 효과 `target`, 연결선 `from` · `to`, `anchor`, `slide:` 하이퍼링크, `SlideRef`의 `to`, 키를 받는 스키마 필드가 범위에 없는 키를 가리킴. 효과의 `trigger`가 슬라이드에 없는 소리나 비디오, 또는 그 소리나 비디오에 없는 책갈피를 가리킴. 링크가 덱에 없는 사용자 지정 쇼 `id`를 가리킴. `SlideRef`의 오류는 빌드와 내보내기를 막지 않는다([deck-inputs.md](deck-inputs.md) 「덱 구조를 읽는 컴포넌트」의 진단) | 범위 안의 키 중 선택, 소리나 비디오의 책갈피 중 선택, 덱의 사용자 지정 쇼 `id` 중 선택 | 아니요 |
| `chart-range-outside` | 경고 | `source` | 가져온 차트나 확장 차트의 수식이 파트에 포함된 통합 문서에 없는 시트나 셀 범위를 가리킴 | 없음 | 아니요 |
| `asset-missing` | 오류 | `source` | 덱 폴더에 없는 파일 경로 | 가까운 파일 중 선택 | 아니요 |
| `preserved-invalid` | 오류 | `source` | 보존 파일이 `preserved/manifest.json`의 기록과 다르거나 목록에 없음, 또는 보존 XML을 읽을 수 없음 | 없음 | 아니요 |
| `part-invalid` | 오류 | `source` | registry가 쓴 파트를 모델이 읽지 못함(차트 통합 문서를 쓸 수 없는 경우 포함) | 없음 | 아니요 |
| `library-invalid` | 오류 | `library` | 라이브러리 컴포넌트의 규칙 위반(행 길이가 다른 표, 「차트 검사」의 경우) | 컴포넌트마다 정한다 | 아니요 |
| `design-unknown` | 오류 | `library` | 컴포넌트에 없는 디자인 아이디를 `design`에 씀([component-model.md](component-model.md) 「적합성 검사」) | 기본 디자인, 제안 | 예 |
| `design-alias` | 정보 | `library` | 컴포넌트와 디자인을 함께 고정한 별칭 태그(`ChevronSteps`)를 씀. `expected`는 대신 쓸 컴포넌트와 디자인이다 | 없음 | 아니요 |
| `design-content-hidden` | 정보 | `library` | 지금 디자인이 그리지 않는 역할 값이나 반복 항목이 호출에 있음. `expected`는 그 역할 경로와 반복 항목 번호다 | 없음 | 아니요 |
| `design-needs-contract` | 오류 | `library` | 호출의 디자인이 덱이 고정한 계약 버전보다 새 계약을 요구함. `actual`은 고정한 계약 버전, `expected`는 필요한 계약 버전이다([deck-inputs.md](deck-inputs.md) 「공용 컴포넌트의 버전」) | 없음 | 아니요 |
| `frame-in-box` | 오류 | `layout` | `Box`나 항목 props로 배치하는 요소에 `frame` | `frame`을 `width` · `height`로 바꾸거나 `Box` 밖으로 옮기기, 제안 | 아니요 |
| `layout-estimated` | 정보. 빌드마다 한 번 | `layout` | 글꼴 파일 없이 추정으로 배치해, 이 빌드의 `layout-` 진단이 실제 줄바꿈과 다를 수 있음 | 앱 글꼴 위치(`TYPECORE_FONTS`, 편집기 설정 `typeslides.fonts`) 지정, 제안 | 아니요 |
| `layout-overflow` | 경고. 작성 모듈에서 에이전트 편집이 새로 만들면 `apply_edit`이 거부한다 | `layout` | 텍스트가 필요한 줄 수가 상자에 들어가는 줄 수보다 많음 | 들어맞는 글자 크기나 `normAutofit` 적용, 제안 | 아니요 |
| `layout-off-slide` | 텍스트가 있는 도형은 오류, 장식은 경고 | `layout` | 상자가 슬라이드 경계 밖으로 나감 | 슬라이드 안으로 옮기기, 제안 | 아니요 |
| `layout-overlap` | 경고. 텍스트가 있는 두 도형의 텍스트 사각형이 겹치면 오류 | `layout` | 두 요소가 겹침 | 없음 | 아니요 |
| `gap-below-limit` | 오류 | `layout` | 배치의 음수 간격이 그 방향에서 가장 짧은 항목(격자는 열이나 행)의 길이만큼이거나 그보다 더 작아, 뒤 항목이 앞 항목보다 뒤에서 시작하지 않음. 배치마다 하나를 내고, 이 배치에는 아래 두 코드를 내지 않는다(「배치의 공간 부족」) | 없음 | 아니요 |
| `layout-items-overflow` | 경고 | `layout` | 배치(`Box`나 슬라이드 자체의 배치)의 항목이 안쪽 여백을 뺀 공간 밖으로 나감. 배치마다 하나를 낸다(「배치의 공간 부족」) | 없음 | 아니요 |
| `layout-items-shrunk` | 정보 | `layout` | 배치에 공간이 부족해 항목이 놓는 방향으로 작성한 길이보다 짧게 놓임. 배치마다 하나를 내고, 항목이 공간 밖으로 나간 배치에는 내지 않는다(「배치의 공간 부족」) | 없음 | 아니요 |
| `font-substituted` | 경고. 대체 글꼴의 측정이 줄바꿈을 바꾸면 오류 | `layout` | 쓴 글꼴 대신 다른 글꼴로 측정함 | 테마 글꼴과 앱 글꼴 중 선택 | 아니요 |
| `density` | 경고 | `composition` | 줄 수나 자동 맞춤 비율이 덱 정책을 넘음 | 없음 | 아니요 |
| `style-divergent` | 경고 | `style` | 같은 슬라이드 레이아웃의 같은 개체 틀에서 적용 값이 다수의 슬라이드와 다름 | 다수 값, 제안 | 아니요 |
| `override-redundant` | 정보 | `style` | 작성 값이 상속한 적용 값과 같음 | prop 삭제, 안전 | 아니요 |
| `hex-theme` | 경고 | `style` | 색을 쓴 슬라이드, 슬라이드 레이아웃, 슬라이드 노트, 차트에 적용되는 테마 색과 같은 16진 색. 테마 재정의와 색 대응 재정의를 반영한다 | `{ scheme: <슬롯> }`으로 바꿈, 값이 정확히 같을 때 안전 | 아니요 |
| `contrast-low` | 경고 | `accessibility` | 텍스트의 적용 색과 그 뒤 단색 배경의 대비가 덱 정책의 문턱보다 낮음(「시각 검토 진단」) | 문턱을 넘는 테마 색 중 선택 | 아니요 |
| `contrast-theme-slot` | 경고 | `accessibility` | 두 테마 색 슬롯의 짝이 덱 여러 곳에서 `contrast-low`를 냄. 원문 위치는 `<Theme>`의 그 슬롯이다 | 없음 | 아니요 |
| `letter-spacing-cjk` | 경고 | `style` | `Hang` · `Hans` · `Hant` · `Jpan` 런의 자간(`spc`)이 적용 크기에 대한 덱 정책의 비율을 넘음 | 비율 안의 자간, 제안 | 아니요 |
| `line-pitch-tight` | 경고 | `style` | 측정한 줄 간격이 적용 크기에 대한 덱 정책의 비율보다 작음 | 비율을 지키는 줄 간격, 제안 | 아니요 |
| `alignment-drift` | 경고 | `layout` | `Box` 밖의 형제 요소들의 가장자리가 덱 정책의 거리 안에서 서로 다름 | 다수 가장자리로 맞춤, 제안 | 아니요 |
| `size-unanchored` | 경고 | `style` | 작성한 글자 크기가 덱 정책의 글자 크기 단계와 상속한 개체 틀 크기에 모두 맞지 않고, 덱에서 정책의 허용 횟수보다 많이 나옴. 그 크기를 쓴 모든 요소에 낸다 | 가까운 단계 크기 중 선택 | 아니요 |
| `repetition-run` | 경고 | `composition` | 구조 지문이 같은 슬라이드가 덱 정책의 길이 이상 이어짐(「구조 지문」) | 없음 | 아니요 |
| `rhythm-breathing-dense` | 경고 | `composition` | 계획의 리듬이 `breathing`인 슬라이드의 줄 수나 최상위 묶음 수가 덱 정책을 넘음 | 없음 | 아니요 |
| `plan-invalid` | 오류 | `plan` | 계획 파일이 `catalog/plan.schema.json`에 맞지 않음. 원문 위치는 계획 파일의 그 항목이다 | 없음 | 아니요 |
| `plan-slide-missing` | 경고 | `plan` | 계획한 슬라이드 키가 덱에 없거나 계획과 순서가 다름 | 없음 | 아니요 |
| `plan-slide-unplanned` | 경고 | `plan` | 계획 파일이 있는 덱에서 계획에 없는 슬라이드 | 없음 | 아니요 |
| `plan-title-mismatch` | 경고 | `plan` | 슬라이드 제목 텍스트가 계획의 제목을 담지 않음 | 계획의 제목, 제안 | 아니요 |
| `morph-unpaired` | 경고 | `structure` | 모핑 화면 전환이 있는 슬라이드의 `morph` 값이 앞 슬라이드에 없거나, `morph`를 쓴 도형이 어느 모핑 화면 전환에도 참여하지 않음([components.md](components.md) 「모핑 짝」) | 앞 슬라이드의 `morph` 값 중 선택 | 아니요 |
| `deck-types-stale` | 정보(언어 서버만) | `source` | `.typeslides/deck.d.ts`가 마지막 마스터나 슬라이드 레이아웃 변경보다 오래됨 | 선언 파일 전체를 빌드가 주는 선언으로 바꾸는 편집, `MachineApplicable`. 클라이언트가 적용한다 | 아니요 |
| `alt-text-missing` | 경고 | `accessibility` | 그림, 차트, 그래픽 프레임, 미디어, OLE 개체, 텍스트 없는 도형에 `descr`도 장식 표시(`adec:decorative`)도 없음(「접근성 진단」) | 장식으로 표시, 제안 | 아니요 |
| `slide-title-missing` | 경고 | `accessibility` | 슬라이드에 제목 개체 틀(`title` · `ctrTitle`)이 없거나 제목 글자가 비어 있음 | 없음 | 아니요 |
| `slide-title-duplicate` | 정보 | `accessibility` | 두 슬라이드의 제목 글자가 공백을 정규화한 뒤 같음. 뒤의 슬라이드에 낸다 | 없음 | 아니요 |
| `reading-order` | 경고 | `accessibility` | 텍스트가 있는 요소의 원문 순서가 보이는 순서와 다름(「접근성 진단」) | 보이는 순서로 원문 순서 바꾸기. 순서가 바뀌는 요소끼리 겹치지 않을 때만 제안 | 아니요 |
| `table-header-missing` | 경고 | `accessibility` | 표의 `firstRow`가 꺼져 있음 | `firstRow` 켜기, 제안 | 아니요 |
| `comparison-unequal` | 경고 | `composition` | 계획의 의도가 `equal-comparison`인 슬라이드에서 비교하는 최상위 배치 항목의 너비가 `alignmentTolerance`보다 다르거나 구조 지문이 다름 | 항목을 남은 공간 나누기로 바꾸기(`flexGrow: 1`, `flexBasis: 0`), 제안 | 아니요 |
| `focus-competing` | 경고 | `composition` | 계획의 의도가 `focal-claim`인 슬라이드에서 제목 밖의 가장 큰 적용 글자 크기를 둘 이상의 요소가 씀 | 없음 | 아니요 |
| `term-variant` | 경고 | `terms` | 덱 용어집의 `avoid` 표기가 나옴([deck-inputs.md](deck-inputs.md) 「덱 용어집」) | `use` 표기로 바꾸기, 제안 | 아니요 |
| `term-translation` | 경고 | `terms` | 언어 변형의 번역문이 원문 용어의 `translations` 표기를 담지 않거나 `keep` 표기를 바꿈 | 없음 | 아니요 |
| `term-spelling-split` | 정보 | `terms` | 정규화하면 같은 두 표기가 덱에 함께 나오고 용어집 항목이 없음 | 많은 쪽 표기로 바꾸기, 선택 | 아니요 |
| `glossary-invalid` | 오류 | `terms` | 덱 용어집이 `catalog/glossary.schema.json`에 맞지 않음 | 없음 | 아니요 |
| `data-missing` | 오류 | `data` | 데이터 참조의 파일이 덱 폴더에 없음([deck-inputs.md](deck-inputs.md) 「데이터 원본」) | 덱의 가까운 데이터 파일 중 선택 | 아니요 |
| `data-format` | 오류 | `data` | 읽지 않는 형식(`.xls`, `.xlsb`, `.ods`)이거나 해석할 수 없는 파일 | 없음 | 아니요 |
| `data-encoding` | 오류 | `data` | CSV를 BOM, `encoding` 옵션, UTF-8 가운데 정해진 인코딩으로 읽을 수 없음 | 인코딩 옵션 더하기, 선택 | 아니요 |
| `data-ref-invalid` | 오류 | `data` | 시트, 셀, 범위, 정의된 이름, JSON 경로가 없거나 문법이 틀림 | 가까운 시트 이름이나 정의된 이름 중 선택 | 아니요 |
| `data-column-missing` | 오류 | `data` | 행 범위의 머리글에 없는 열 이름 | 머리글의 열 이름 중 선택 | 아니요 |
| `data-value-missing` | 경고 | `data` | 가리킨 셀이 비었거나 수식에 저장된 값이 없음 | 없음 | 아니요 |
| `data-value-error` | 경고 | `data` | 셀 값이 Excel 오류 값(`#DIV/0!` 등) | 없음 | 아니요 |
| `data-type` | 경고 | `data` | 값의 종류가 받는 prop과 맞지 않음(차트 값에 글자) | 없음 | 아니요 |
| `footnote-unplaced` | 경고 | `structure` | 각주가 있는 슬라이드에 `Footnotes`가 없고 덱에 `SourceList`도 없음 | 슬라이드에 `Footnotes` 넣기, 제안 | 아니요 |
| `agenda-highlight-unknown` | 경고 | `structure` | `Agenda`의 `highlight`가 `"current"` · `"none"`도 덱의 어느 섹션 이름도 아님. `expected`는 덱의 섹션 이름이다 | 섹션 이름 중 선택 | 아니요 |
| `translation-missing` | 경고. 언어 변형을 빌드할 때만 | `variants` | 번역 단위에 번역이 없음([deck-inputs.md](deck-inputs.md) 「문서 변형」) | 없음 | 아니요 |
| `translation-stale` | 경고 | `variants` | 번역한 뒤 원문 글자가 바뀜 | 없음 | 아니요 |
| `override-unresolved` | 경고 | `variants` | 변형 파일의 출처 키가 원문 리터럴을 찾지 못함 | 항목 지우기, 제안 | 아니요 |
| `variant-invalid` | 오류 | `variants` | `variants` 설정이나 변형 파일이 스키마에 맞지 않거나, 모르는 축 · 아이디, 리터럴과 종류가 다른 값, 표시 수가 다른 번역 | 없음 | 아니요 |
| `library-update-available` | 정보 | `library` | 덱이 고정한 공용 컴포넌트의 버전보다 새 버전이 있음([deck-inputs.md](deck-inputs.md) 「공용 컴포넌트의 버전」) | 없음 | 아니요 |
| `library-version-unknown` | 오류 | `library` | `library`에 고정한 버전이 registry에 없음 | 없음 | 아니요 |
| `library-text-missing` | 경고(`typeslides check-designs`) | `library` | 패키지가 다룬다고 밝힌 언어의 화면 문구에 레코드의 키가 없거나, 레코드에 없는 키가 남음([component-model.md](component-model.md) 「화면 문구」). `expected`는 언어와 키다 | 없음 | 아니요 |
| `kit-invalid` | 오류 | `library` | 키트 레코드가 규칙을 어김(`typeslides kit check`: 없는 계약, 겹치는 `replaces`, 없는 `defaults`, 공개하지 않은 버전, 마스터 컴포넌트, 범위 밖의 import), 또는 덱의 키트 복사본이 읽히지 않거나 `kits`의 버전과 다름([component-model.md](component-model.md) 「키트」). `actual`은 이유의 식별자, `expected`는 그 이유가 담는 값이다 | 없음 | 아니요 |
| `batch-invalid` | 오류(`typeslides batch`) | `data` | `batch.json`이 스키마에 맞지 않거나, 모르는 변수, 머리글에 없는 열, 수 변수의 대응에 쓴 `format`, 여러 조합의 `name`에 없는 `{변형}`, 이름이 같은 조합, 덱 폴더 안의 `out`, `only`에 없는 키([deck-inputs.md](deck-inputs.md) 「일괄 생성」) | 없음 | 아니요 |
| `batch-value-type` | 오류(`typeslides batch`, 행마다) | `data` | 행 값을 변수 종류로 바꿀 수 없음 | 없음 | 아니요 |
| `batch-name-duplicate` | 오류(`typeslides batch`, 행마다) | `data` | 다른 행과 같은 파일 이름을 만드는 행. `expected`는 다른 행의 번호([deck-inputs.md](deck-inputs.md) 「일괄 생성」) | 없음 | 아니요 |
| `batch-range-below` | 경고(`typeslides batch`) | `data` | 셀 범위 바로 아래에 값이 있는 행이 있음 | 없음 | 아니요 |
| `import-renamed` | 경고 | `source` | 모듈이 TypeSlides의 패키지 이름(`@slideglance/components`, `@slideglance/library`)을 가져옴. 덱마다 하나이고, 이름이 가리키는 TypeSlides 패키지로 빌드함 | 모든 모듈의 `import`를 TypeSlides 패키지 이름으로 바꾸기(`typeslides upgrade-components`도 같음) | 아니요 |
| `lint-<규칙>` | 규칙마다 | `source` | 린트 프로파일의 규칙 위반(「린트 프로파일」) | 규칙마다 | 아니요 |

`placeholder-unpaired`는 경고다. PowerPoint는 짝이 없는 개체 틀을 상속 없이 그리고, 가져온 덱에도 그런 개체 틀이 있기 때문이다.

`unit-invalid`의 `type_expressible`은 단위 차분 시험이 타입과 파서를 같게 유지할 때 성립한다.

키를 받는 스키마 필드는 registry의 도형 참조 표(`Registry::shape_references`: 공유 표 `SHAPE_REFERENCES`와 TypeSlides의 표)에 있는 필드다. 타이밍 대상과 빌드 요소의
`spid`, 연결선의 `stCxn` · `endCxn`(`a:CT_Connection@id`), 컨트롤의 `p:CT_Control@spid`, OLE 개체의 `spid`,
`p14` 미디어 책갈피와 `a14` 카메라 도구의 `spid`가 여기에 속한다. 숫자가 아닌 문자열은 같은 파트의 키로 해석한다.
숫자로만 된 문자열과 VML 도형 아이디(`_x0000_s1026`)는 도형 번호로 읽으므로 키로 쓸 수 없고, registry가
`value-invalid`로 거부한다. VML 도형 아이디를 쓴 참조는 쓴 그대로 둔다.

### 시각 검토 진단

시각 검토 진단은 렌더 그림을 보지 않고 배치와 상속 해석의 결과에서 계산한다. 문턱은 모두 덱
정책(「덱 정책」)에서 읽고, 정책에 키가 없으면 그 검사를 실행하지 않는다. 대비 문턱만 기본값이 있다.
검사 대상은 슬라이드 도형 트리의 요소이고, 개체 틀은 상속한 상자와 서식으로 검사한다. 마스터와 슬라이드
레이아웃의 도형은 검사하지 않는다. `typeslides-doc`의 `review`가 빌드한 덱에서 이 진단과 배치 보고의 `layout-` 진단을
계산하고, `typeslides check`는 빌드 진단 다음에 이 진단을 출력한다.

- **`contrast-low`**: 텍스트 런의 적용 색과 그 텍스트 뒤의 배경 색으로 WCAG 2 대비율을 계산한다. 배경은
  도형의 채우기이고, 채우기가 없으면 쌓임 순서에서 그 아래에 있고 텍스트 사각형을 덮는 도형의 채우기,
  그것도 없으면 슬라이드 · 슬라이드 레이아웃 · 마스터 순으로 상속한 배경이다. 적용 크기가 18pt 이상이거나
  굵게 쓴 14pt 이상이면 큰 텍스트 문턱 3.0을, 그 밖에는 4.5를 쓴다(WCAG 2의 큰 텍스트 정의와 문턱이
  기본값이다). 채우기가 투명도를 가지면 그 아래에 보이는 색과 섞은 색이 배경이고, 아래에 단색이 없으면
  슬라이드의 흰색과 섞는다. 배경이 단색이 아니면(그라데이션, 그림, 무늬) 대비를 계산하지 않고 배치 보고에
  렌더 사유를 남긴다. 윤곽선(`a:ln`)을 단색으로 칠한 런은 글자 채우기 색과 윤곽선 색 가운데 배경과 대비가 큰 쪽으로
  판정한다. 글자의 가장자리를 그리는 색이 윤곽선 색이기 때문이다.
- **`style-divergent`**: 텍스트 색은 배경이 같은 등급인 슬라이드끼리 비교한다. 등급은 슬라이드 배경의
  상대 휘도가 흰 텍스트와 검은 텍스트의 대비가 같아지는 값(0.179)보다 작은 어두운 배경, 그 밖의 단색 배경인
  밝은 배경, 단색이 아닌 배경의 셋이다. 텍스트 색은 배경을 따르므로, 어두운 배경의 흰 텍스트는 밝은 배경
  슬라이드의 검은 텍스트와 다르게 쓴 것이 아니다. 개체 틀의 상자와 글자 크기는 배경과 관계없이 비교한다.
- **`contrast-theme-slot`**: 텍스트 색과 배경 색이 모두 테마 색 슬롯에서 온 `contrast-low`는 슬롯 짝별로
  모은다. 마스터의 테마 색과 색 대응을 그대로 쓰는 슬라이드만 모으고, 테마 색이나 색 대응을 재정의한 슬라이드의 요소에는 요소별
  진단을 낸다. 같은 짝이 둘 이상의 요소에서 나오면 요소별 진단 대신 덱 수준 진단 하나를 내고, 원문 위치는
  `<Theme>`의 그 슬롯(덱 맥락이 테마 색마다 둔 원문 위치), `expected`는 짝과 요소 수다. 테마를 고칠지는
  작성자가 정한다.
- **`letter-spacing-cjk`**: 런의 문자 체계는 `typeslides-text`가 글꼴 대체에 쓰는 분류로 정하고,
  `Hang` · `Hans` · `Hant` · `Jpan`에 같은 비율을 적용한다(「한·중·일 문자는 같은 규칙으로 다룬다」,
  [architecture.md](architecture.md) 「설계 원칙」).
- **`line-pitch-tight`**: `typeslides-text`가 측정한 기준선 사이 거리를 적용 크기로 나눈 값을 비교한다.
  `lnSpc` 퍼센트는 비교하지 않는다. 제목에 흔한 90% 줄 간격도 글꼴의 줄 높이에 따라 측정한 거리는
  충분할 수 있기 때문이다.
- **`alignment-drift`**: 같은 부모 아래 `Box` 밖에 놓인 형제 요소의 왼쪽, 오른쪽, 위, 아래 가장자리를
  비교한다. 두 가장자리가 같지 않고 덱 정책의 거리 안에 있으면 보고한다. `Box` 안의 요소는 배치가 정렬을
  정하므로 검사하지 않는다.

### 배치의 공간 부족

배치가 항목을 놓기에 공간이 모자라면 `layout-items-overflow`나 `layout-items-shrunk`를, 음수 간격이 하한
이하면 `gap-below-limit`을 낸다. 덱 정책의 키 없이 늘 실행한다. 검사하는 배치는 덱의 모듈에 쓴 `Box`(문서 컴포넌트 안의 `Box`를 포함한다)와, 흐름에 놓는 항목이 있는 슬라이드 자체의
배치다. 라이브러리 컴포넌트가 전개한 `Box`는 덱에서 고칠 수 없으므로 검사하지 않는다. 원문 위치는 그 `Box`이고, 슬라이드 자체의
배치면 `Slide`다. 배치 하나에 세 진단 가운데 하나만 내며, 아래에 적은 순서로 먼저 해당하는 것을 낸다.

- **`gap-below-limit`**: 간격은 그 방향에서 가장 짧은 항목(격자는 가장 좁은 열이나 가장 낮은 행, 여러 줄로 놓는 배치의 줄 사이는
  가장 짧은 줄) 길이의 음수보다 커야 한다([components.md](components.md) 「음수 간격」). 그 이하면 뒤 항목이 앞 항목보다 먼저
  시작하거나 같은 위치에서 시작하므로 오류다. `actual`은 방향마다 그 간격(`-5cm across`), `expected`는 하한
  (`more than -5cm across`)이다.
- **`layout-items-overflow`**: 배치가 놓은 항목이 안쪽 여백을 뺀 공간 밖으로 나가면 낸다. 가로와 세로를 모두 검사하고,
  `position`으로 흐름에서 뺀 항목은 제외한다. `actual`은 방향마다 항목에 필요한 길이(`17cm across`, `3cm down`), `expected`는
  배치에 있는 길이다.
- **`layout-items-shrunk`**: 가로 배치나 세로 배치가 항목을 놓는 방향으로 작성한 길이보다 짧게 놓으면 낸다. `actual`은 그런 항목마다
  놓인 길이, `expected`는 작성한 길이다. `auto`, 퍼센트, 남은 공간 나누기로 정한 항목에는 작성한 길이가 없으므로 해당하지 않는다.
  항목의 `minWidth` · `maxWidth`가 정한 길이는 작성한 길이에 반영한다.
- 0.005인치(4,572EMU)보다 짧은 차이는 보고하지 않는다. 계산한 두 사각형 사이의 반올림 차이를 부족으로 판정하지 않기 위해서다.
- 텍스트가 자기 상자를 넘치는 경우는 `layout-overflow`가, 배치가 슬라이드 밖으로 나가는 경우는 그 안의 요소마다
  `layout-off-slide`가 보고한다.

### 접근성 진단

접근성 진단은 덱 정책의 키 없이 늘 실행한다. 화면 읽기 프로그램이 PPTX에서 읽는 값(대체 텍스트, 제목, 도형 트리 순서, 표
머리글)을 검사하므로 덱의 서식 선택과 관계없기 때문이다. 대비 진단(`contrast-low`)은 「시각 검토 진단」이 정한다.

- **`alt-text-missing`**: 대상은 슬라이드 도형 트리의 그림, 차트와 확장 차트, SmartArt와 그래픽 프레임, 미디어, OLE 개체,
  텍스트가 없는 도형이다. `descr`이 비어 있지 않거나 `adec:decorative`(값 1)가 있으면 통과한다. `Box group`의 장식 도형과
  배경으로 표시한 도형은 장식 표시를 쓴 것이므로 통과한다. 공용 컴포넌트가 전개한 요소는 그 컴포넌트가 대체 텍스트 prop을
  받을 때만 낸다.
- **`slide-title-missing`**: 제목 개체 틀(`type`이 `title` 또는 `ctrTitle`)이 없거나, 있어도 공백을 뺀 글자가 없다. 숨긴
  슬라이드도 검사한다.
- **`reading-order`**: 슬라이드의 텍스트가 있는 최상위 요소와 배치 항목을 원문 순서(도형 트리 순서)로 나열하고, 같은 요소를
  보이는 순서(위쪽 끝이 같은 줄로 보는 범위 안이면 같은 줄, 줄 안에서는 왼쪽부터, `rtl` 덱은 오른쪽부터)로 나열해 처음 다른
  자리에 낸다. 같은 줄로 보는 범위는 두 상자 높이 가운데 작은 값의 절반이다. 대상은 자유 위치 요소, 칸을 지정한 격자
  항목(`gridRow` · `gridColumn`), 역방향(`row-reverse`, `column-reverse`) 배치의 항목이다. 순서대로 채우는 배치의 항목은 원문
  순서가 곧 보이는 순서이므로 검사하지 않는다.
  진단은 처음 다른 요소 하나에 내고, 검사 결과는 원문의 자리와 보이는 자리가 다른 요소 전부를 요소 경로로 답한다
  (`ReviewMemo::out_of_order`). 진단을 내지 않은 슬라이드의 답은 비어 있다.
- **`table-header-missing`**: 텍스트가 있는 행이 둘 이상인 표만 검사한다.

`comparison-unequal`과 `focus-competing`은 계획 파일의 `intent`가 있는 슬라이드에서만 실행한다. 비교하는 항목은 슬라이드의
최상위 `Box` 가운데 직계 자식이 둘 이상이고 자식들의 구성(같은 라이브러리 컴포넌트, 같은 프리셋 도형 수)이 같은 첫
`Box`의 자식이다.

### 차트 검사

차트 라이브러리 컴포넌트는 다음 경우를 `library-invalid`로 거부한다.

| 경우 | 대상 | 빠져나가는 방법 |
| --- | --- | --- |
| 값 축의 최솟값이 0보다 크다 | 크기를 막대 길이로 나타내는 `BarChart`(가로 막대와 세로 막대). `LineChart`는 대상이 아니다 | `truncatedAxis` prop. 작성자가 축을 자른 것을 명시하는 라이브러리 prop이고 모델에는 아무것도 쓰지 않는다 |
| 보조 축의 항목 영역이 주 축과 다르다 | 보조 축을 쓰는 모든 차트 라이브러리 컴포넌트 | 없음. 두 차트로 나눈다 |

`truncatedAxis`처럼 모델에 쓰지 않는 prop은 라이브러리 컴포넌트에만 둔다. 기본 컴포넌트의 props는 모델
요소에 1:1로 대응한다.

## 린트 프로파일

린트 프로파일(lint profile)은 oxc AST와 평가한 트리에 registry 정보를 더해 검사하는 규칙 묶음이다.
`typeslides check`, 언어 서버, `apply_edit`이 같은 프로파일을 실행한다.

| 규칙 | 거부하는 것 | 코드 | 심각도 |
| --- | --- | --- | --- |
| `import-scope` | `@typeslides/components`, `@typeslides/library`와 덱 안의 상대 경로 모듈 밖의 import, `primitives/*`와 `preserved` 진입점 | `lint-import-scope` | 오류 |
| `statement-subset` | import, 리터럴 `const` 바인딩, 리터럴 인자의 `data(…)`로 초기화한 최상위 `const`, JSX를 돌려주는 함수 컴포넌트, `export` 밖의 문 | `lint-statement-subset` | 경고 |
| `expression-subset` | 리터럴(`NaN`과 `Infinity` 포함), 리터럴에 묶인 식별자, 리터럴의 템플릿 리터럴, JSX를 돌려주는 화살표 함수를 쓴 `.map`, 리터럴 객체의 펼침, 리터럴 조건의 삼항 연산, 데이터 참조(`data(…)` 상수의 리터럴 인자 메서드 호출, `rows()` 결과의 `.map`과 행 객체의 메서드 호출) 밖의 식 | `lint-expression-subset` | 경고 |
| `unit-required` | 단위가 있는 prop의 `0`이 아닌 맨 숫자 | `unit-missing` | 오류 |
| `theme-colour` | 테마 색과 같은 16진 색 | `hex-theme` | 경고 |
| `convenience-first` | 편의 prop이 있는데 쓴 스키마 prop(`spPr.xfrm` 대신 `frame`) | `lint-convenience-first` | 경고 |
| `library-first` | 라이브러리 컴포넌트의 전개와 같은 기본 컴포넌트 트리(`Shape placeholder={{ type: "title" }}` 대신 `Title`) | `lint-library-first` | 경고 |
| `map-key` | `.map`이 만든 요소에 `key`가 없음 | `lint-map-key` | 경고 |

문과 식을 제한하는 규칙의 근거는 편집할 수 있는지다. 계산으로 만든 값은 출처가 없어 편집기에서
잠기고([components.md](components.md) 「props 규칙」), 결정성은 이미 실행 환경이 보장한다.
`library-first`의 수정안은 `Registry::raise`가 제안하고, 잔여 props의 출력 크기가 기본 컴포넌트 형식의
절반보다 작을 때만 제시한다. 이 문턱은 설정에 둔다.

| 프로파일 | 적용하는 모듈 | 실행하는 검사 |
| --- | --- | --- |
| 작성(`authored`) | 가져오기 표시가 없는 모듈 | registry 검사와 위 규칙 전부. `apply_edit`은 새 `layout-overflow`도 거부한다 |
| 가져옴(`imported`) | 첫 줄에 `// typecore: imported`가 있는 모듈, 또는 덱 설정의 경로 규칙이 지정한 모듈 | registry 검사만. `apply_edit`은 `layout-overflow`로 거부하지 않는다 |

`unit-required`는 작성자가 쓴 수만 검사한다. 라이브러리 호출은 선언한 단위 prop과, 전개의 루트 컴포넌트
스키마 props로 쓴 잔여 props와 `shape`를 쓴 그대로 읽는다. 라이브러리 전개와 registry가 채운 기본값이
파일 단위로 쓴 수는 작성자가 쓴 것이 아니므로 검사하지 않는다. `custGeom` 경로(`a:path`와 그 점)는 경로마다
정한 좌표계로 쓰므로 맨 숫자를 받는다.

모듈 단위로 프로파일을 정하고 요소 단위로는 표시하지 않는다. 덱 설정의 경로 규칙은 표시보다 우선한다. 가져오기 표시를 쓰고 지우는 규칙은
[import-restructuring.md](import-restructuring.md) 「가져온 모듈의 표시」가 정한다. 표시가 남은 모듈에는
원래 덱의 16진 색, 잔여 props가 있는 라이브러리 형식, 스키마 prop이 남아 있으므로 `theme-colour`,
`library-first`, `convenience-first`를 실행하지 않는다. 표시를 지운 모듈에는 그런 잔여가 없다.

## 작성 안내, 카탈로그, 슬라이드 패턴

에이전트는 다음 순서로 정보를 받는다.

| 순서 | 정보 | 받는 때 | 형식 | 크기 상한 |
| --- | --- | --- | --- | --- |
| 0 | 작성 안내 | 세션마다 한 번. 캐시되는 앞부분 | 규칙, 색인, 작성 계층 타입 | 19,400자 |
| 1 | 덱 맥락(`describe_deck`) | 기존 덱의 첫 호출, 마스터나 슬라이드 레이아웃을 바꾼 뒤 | JSON | 시험으로 정한 상한 |
| 2 | 슬라이드 패턴(`search_patterns`) | 새 슬라이드를 쓰기 전 | 찾는 말에 가장 가까운 패턴 셋: 패턴 의도, 계약, 디자인, 대상 덱의 슬라이드 레이아웃, 역할별 수용량 | 패턴 하나가 패턴 호출 하나 |
| 3 | 상세 카드(`get_component`) | 안내에 없는 컴포넌트나 기본 계층 컴포넌트가 필요할 때 | 한 줄 설명, 쓰는 상황, 계약과 디자인(라이브러리 컴포넌트), 자식 규칙, 단위 · 범위 · 기본값을 담은 props, 전개 결과, 예제 | 카드 하나에 2,100자 |
| 4 | 진단과 차이 보고(`apply_edit`) | 쓸 때마다 | 진단 레코드와 배치 차이 | 바뀐 만큼 |
| 5 | 렌더(`render`) | 배치 보고가 렌더 사유를 표시한 요소에서 스킬이 고를 때 | PNG | |

표의 「받는 때」는 각 질의가 답하는 시점이고, 질의를 호출하는 순서는 작성 스킬이 정한다(「빌더와 스킬의
경계」).

**작성 안내**는 registry가 생성하는 시스템 프롬프트이고 영어로 쓴다. 담는 규칙과 그 코드는 다음과 같다.
원문은 `@typeslides/components`, `@typeslides/library`, 덱 모듈만 import한다(`lint-import-scope`). 쓸 수 있는 문과 식은
import, `export default`인 슬라이드 컴포넌트, 리터럴 상수, `key`가 있는 리터럴 배열의 `.map`, 덱 안의
작성자 컴포넌트 호출, 데이터 참조([deck-inputs.md](deck-inputs.md) 「참조 API」)이다(`lint-statement-subset`, `lint-expression-subset`, `lint-map-key`). 길이, 글자
크기, 각도, 퍼센트에는 늘 단위를 붙인다(`unit-missing`, `unit-invalid`). 테마 색과 같은 16진 색은 테마 색
이름으로 쓴다(`hex-theme`). `Box` 안에서는 `frame` 대신 항목 props로 크기를 정한다(`frame-in-box`).
라이브러리 컴포넌트가 있으면 그 전개와 같은 기본 컴포넌트 트리를 쓰지 않는다(`lint-library-first`). 규칙
뒤에 색인과 작성 계층 타입을 붙인다. 작업 순서(패턴에서 시작하기, 차이 보고 읽기, 오류를 고친 뒤 다음
슬라이드로 가기, 안전 수정안 적용)와 개체 틀을 먼저 쓰는 판단은 코드가 없으므로 작성 스킬이 담는다.

- 안내의 줄은 규칙 줄, 색인, 작성 계층 타입뿐이다. 규칙 줄은 린트 규칙이나 registry 진단 코드 하나에
  대응하고, 시험이 규칙 줄의 아이디를 코드 목록과 대조한다. 색인과 타입 밖에서 코드가 없는 줄이 있으면
  시험이 실패하므로, 기계가 검사하지 않는 문장은 안내에 쓸 수 없다.
- 안내는 정렬하고 날짜를 넣지 않아 결정적으로 생성한다. 그래서 프롬프트 캐시가 세션 사이에 유지되고,
  덱 맥락은 안내 뒤에 둔다.
- 기본 계층, 보존 계층, 스키마 props는 안내에 없다. 가져온 값을 원래대로 쓰기 위한 props(`MotionPath`의 `preset` · `marks`,
  `Animate`의 `groupKinds`)도 안내에 없고 상세 카드에만 있다. 기본 컴포넌트의 상세 카드는 「작성 계층에서는 X로
  쓴다」는 안내를 함께 준다.
- 진단이 기대한 값을 담으므로, 에이전트는 오류를 고치려고 카드를 다시 받지 않는다.

**색인**은 작성 계층 컴포넌트마다 분류, 이름, 한 줄 설명이다. **상세 카드**는 컴포넌트 하나의
메타데이터이고, 시험이 모든 계층의 카드를 예외 목록 없이 2,100자 이하인지 검사한다. 카드는 다음 형식으로
쓴다.

- 자식 규칙에서 풀어낸 컴포넌트 목록과 그 역인 부모 목록은 카드에 싣지 않고 `child-rules.json`에 둔다.
  확장 요소를 받는 기본 컴포넌트(`OfficeArtExtension`)는 자식 목록만으로 1만 자를 넘기 때문이다.
- 스키마 props는 prop 이름을 키로 하는 객체이고, 키는 이름순이다. 항목에는 타입, 필수 속성이면
  `required`, 카드의 스키마 타입 안에서 쓰는 XML(`xml`)을 둔다. prop 이름과 같은 이름의 속성, 그리고
  카드의 스키마 타입과 같은 네임스페이스에서 prop 이름과 같은 이름으로 컴포넌트 props를 받는 요소는
  `xml`을 생략한다. 그래서 `xml`이 없는 항목은 타입이 `…Props`이면 요소이고 다른 타입이면 속성이다.
  선택지가 섞인 목록을 받는 반복 선택의 prop(`type: "variants"`)과 편의 prop은 이 규칙에 해당하지 않는다.
  편의 prop은 `writes`에 값을 쓰는 XML 경로를 둔다.
- 열거값이 11개를 넘는 단순 타입의 prop은 `type`에 단순 타입 이름(`a:ST_ShapeType`)을 쓰고
  `values`에 열거값 개수를 둔다.
- 선택지가 40개를 넘는 선택(`xsd:choice`)은 선택지 prop을 카드에 싣지 않고, props의 `choices`에 선택
  필드의 prop 이름(반복 선택이면 그 목록 prop의 이름)과 선택지 개수를 둔다. 확장 요소를 받는 기본
  컴포넌트는 선택지 651개의 이름만으로 8천 자를 넘기 때문이다.
- 카드가 2,100자를 넘으면 상한에 들 때까지 디자인 목록, 계약, 고급 prop의 항목을 차례로 카드에서 옮긴다.
  고급 prop은 이름과 타입을 카드에 남긴다.
- 카드에서 옮긴 항목과 줄인 prop의 전체 항목(열거값을 모두 적은 타입, 선택지별 항목)은 `catalog/card-details.json`에
  컴포넌트 이름별로 둔다. `get_component`는 이 항목을 2,100자 이하의 페이지로 나누어 돌려준다.
- 두 기준값은 모든 카드가 상한 안에 드는 가장 큰 값이다.
- 기본값은 쓰지 않는다. `required: false`, 공통 그룹, 슬롯의 `max` 없음과 `min: 0`, 텍스트를 받지 않는
  자식 규칙의 `text`, 빈 `examples` · `related` · `guidance.instead`, 카드의 `schemaType`과 같은 자식
  규칙과 props의 `schemaType`이 여기에 해당한다. 받는 컴포넌트의 카드가 이미 설명하는 슬롯에는
  `description`을 두지 않는다.

### 슬라이드 패턴

**슬라이드 패턴**(slide pattern)은 슬라이드 수준의 컴포넌트다. 계약(역할, 패턴 의도 태그, 디자인이 채우는 개체 틀 종류)과
디자인(개체 틀과 본문 트리를 놓은 슬라이드 트리)을 `packages/library/patterns/<아이디>/`에 두고, 원문은 `Slide` 안에 패턴 호출
하나를 쓴다(`<KpiRow design="tiles" title="…" metrics={[…]} />`). 패턴 레코드(`catalog/patterns.json`)는 아이디, 한 줄 설명, 패턴
의도 태그, 채우는 개체 틀, 역할(`title`, `items`, `left`, `right`, `metrics`)과 역할별 수용량, 디자인 목록, 계약의 JSON 스키마
경로(「구조화 출력」)를 둔다. 디자인의 본문은 슬라이드 레이아웃의 내용 개체 틀 영역(`Box`의 `area`) 안에 `Box` 그리드와 flex로
쓰고(우세한 근거와 요약이면 `gridTemplateColumns="3fr 7fr"`), `frame`이나 절대 `inset`으로 좌표를 쓰지 않는다. 적합성 검사의
`design-placement`가 이 규칙을 검사한다. 계약, 디자인, 바꾸기 규칙은 [component-model.md](component-model.md) 「슬라이드 패턴」이
정한다.
`search_patterns_in(덱 맥락, 덱 파일, 찾는 말, intent?)`(CLI는 `typeslides catalog patterns --deck <덱>`)는 라이브러리 패턴과 덱의 `components/`에 둔 슬라이드 패턴을 찾는 말로 찾고, `intent`가 있으면 그 태그를 단
패턴만 돌려준다. 찾은 패턴마다 `pattern_layout`이 대상 덱에서 고른 슬라이드 레이아웃과, 그 슬라이드 레이아웃의 개체 틀이 담는 줄 수와
한 줄의 글자 수로 줄인 수용량을 돌려준다. 개체 틀을 채우지 않는 본문 영역의 역할은 패턴의 수용량 그대로다. 모든 예제와 패턴 디자인은 작성
프로파일에서 진단 없이 빌드되어야 카탈로그에 포함한다. 카탈로그 빌드 시험은 패턴 디자인이 요구하는 개체 틀을 모두 둔 공용
마스터(`catalog/examples/_shared`)로 빌드한다.

패턴 의도는 슬라이드 내용 사이의 관계를 나타내는 닫힌 열거형이다. 관계(계획의 `relationships`)와의 대응은
[component-model.md](component-model.md) 「역할 어휘」에 있다.

| `intent` | 내용의 관계 |
| --- | --- |
| `focal-claim` | 주장 하나가 슬라이드를 차지한다 |
| `equal-comparison` | 같은 무게의 대상을 나란히 비교한다 |
| `dominant-evidence` | 큰 근거 하나와 그 근거에서 끌어낸 요약 |
| `parallel-sequence` | 같은 형식의 항목이 순서대로 이어진다 |
| `hub-spoke` | 중심 하나와 그 주변의 요인 |
| `wide-visual` | 넓은 그림이나 차트와 그 설명 |
| `page-field` | 슬라이드 전체를 면 하나로 쓰고 내용을 그 위에 놓는다 |
| `table-record` | 행마다 대상 하나의 속성을 적는 표 |
| `table-metric` | 행이나 열마다 지표의 값을 적는 표 |
| `table-comparison` | 대상을 열로, 비교 기준을 행으로 둔 표 |
| `table-feature` | 기능별 지원 여부를 기호로 적는 표 |
| `table-rating` | 기준별 평가 등급을 적는 표 |
| `table-hierarchy` | 행에 들여쓰기 단계가 있는 표 |

패턴은 표지, 목차, 섹션 구분, 두 안 비교, 수치 강조, 타임라인, 차트와 해설, 마무리 같은 슬라이드와
장치(device)를 배치한 슬라이드를 덮는다. 장치는 슬라이드에서 역할 하나를 맡는 반복되는 구성이다.

| 패턴 | 역할 | `intent` |
| --- | --- | --- |
| 수치 타일 행 | `metrics`(`label`, `value`, `delta`의 목록). 디자인이 `KpiTile`로 그린다 | `parallel-sequence` |
| 타임라인 띠 | `steps`(시점, 제목, 설명의 목록) | `parallel-sequence` |
| 절차 띠 | `steps`. 디자인이 `ProcessSteps`로 그린다 | `parallel-sequence` |
| 우세한 근거와 요약 | `evidence`(차트나 표 컴포넌트 하나, 호출의 자식), `summary` | `dominant-evidence` |
| 인용 | `quote`, `source` | `focal-claim` |
| 중심과 주변 요인 | `center`, `factors`. 디자인이 `HubSpoke`로 그린다 | `hub-spoke` |
| 그림과 설명 | `title`(그림의 설명), `picture` | `wide-visual` |
| 표의 종류별 패턴 | `title`, `table`. 설정 `columns`가 열 너비이고, 계층 표는 설정 `levels`로 행을 들여 쓴다 | `table-*` |

한 덱 안에서 장치 하나는 같은 라이브러리 컴포넌트로 쓴다. 장치의 라이브러리 컴포넌트는
[components.md](components.md) 「라이브러리 컴포넌트」에 있다.

## 덱 맥락

덱 맥락 조회는 빌드한 덱에서 계산하고 TSX 텍스트를 읽지 않는다. 돌려주는 것은 다음과 같다.

- 슬라이드 크기. 덱이 쓰는 작성 단위(cm 또는 in)와 EMU로. 작성 단위는 평가한 트리의 문자열 props에
  쓴 길이에서 정한다. 인치 길이가 미터법 길이(`cm`, `mm`)보다 많으면 `in`이고, 그 밖에는 `cm`이다.
  단위 있는 길이가 없는 트리(EMU 숫자로 쓴 가져온 덱)도 `cm`이다
- 테마 색: 슬롯, 16진 값, 쓰인 횟수. 테마 글꼴: 문자 체계별 제목 글꼴과 본문 글꼴, 그리고 실제로
  측정에 쓰는 글꼴. 그래서 글꼴 대체를 쓰기 전에 안다
- 마스터와 슬라이드 레이아웃: 아이디, 이름, 종류, 그리고 개체 틀마다 `type`, `idx`, 작성 단위의 상자,
  기본 글자 크기, 자동 맞춤, 수용량. **수용량**은 덱의 언어(라틴 문자와 한글 이상)로 쓴 기준 문자열을
  그 상자에서 측정한 본문 크기의 줄 수와 줄당 글자 수다. 작성자는 텍스트가 들어갈지를 쓰기 전에 계산한다.
  기준 문자열은 문자 체계마다 팬그램 한 문장을 되풀이한 것이다(라틴 문자 `The quick brown fox jumps over
  the lazy dog.`, 한글 `다람쥐 헌 쳇바퀴에 타고파.`). 라틴 문자는 항상 측정하고, 한글은 슬라이드에 한글이
  있을 때 측정한다. 줄 수는 상자 높이 안에서 끝나는 줄의 수이고, 줄당 글자 수는 첫 줄의 공백을 포함한
  글자 수다
- 슬라이드마다 키, 슬라이드 레이아웃, 제목 텍스트, 채운 개체 틀, 열린 진단 수
- 관례: 슬라이드 레이아웃과 개체 틀마다 다수의 슬라이드가 쓰는 적용 값(`style-divergent` 검사의
  결과). 작성자는 새 스타일을 만들지 않고 덱의 스타일을 따른다
- 정책: 덱의 문턱, 글자 크기 단계, 간격 토큰(「덱 정책」). 값은 덱 설정 파일에 두고 코드에 두지 않는다
- 계획: 계획 파일이 있으면 그 내용과 `plan-*` 진단(「계획 파일」)
- 문서 변수: 변수마다 코드 이름, 표시 이름, 종류, 값, 쓰인 곳 수(「문서 변수」)
- 덱 용어집 전체([deck-inputs.md](deck-inputs.md) 「덱 용어집」)
- 문서 변형의 축과 선택지([deck-inputs.md](deck-inputs.md) 「문서 변형」)
- 데이터 원본: 파일마다 형식과 상태, 시트 이름([deck-inputs.md](deck-inputs.md) 「데이터 원본」)
- 공용 컴포넌트: 덱이 고정한 버전과 새 버전이 있는 컴포넌트

작성자는 색을 값 대신 테마 색 이름으로 쓴다. 테마를 바꾸면 덱이 따라 바뀐다.

### 덱 정책

덱 정책(deck policy)은 덱 설정 파일에 두는 문턱과 토큰이다. `describe_deck`이 그대로 돌려주고, 진단과
작성 스킬이 같은 값을 읽는다. 키가 없으면 그 키를 읽는 검사는 실행하지 않는다. 길이는 작성 단위로,
비율은 퍼센트나 소수로 쓴다. 덱 정책과 `review`는 빌드한 결과를 검토할 때 읽으므로, 이 값을 바꾸는 편집은 슬라이드를 다시 빌드하지
않고 검토만 다시 한다.

덱 설정 파일(deck config)은 `<덱>/.typeslides/config.json`이다. `policy`에 아래 표의 키를 두고,
`variables`에 문서 변수 모듈의 덱 상대 경로(「문서 변수」)를, `profiles`에 린트 프로파일의 경로 규칙(`imported`, `authored`)을 덱 상대 경로 패턴으로 둔다.
`variants`(문서 변형의 축과 선택지)와 `library`(공용 컴포넌트의 버전 고정)는 [deck-inputs.md](deck-inputs.md)가 정한다. 파일 전체의
형식은 생성한 스키마 `catalog/config.schema.json`이다. 패턴의 `*`는
경로 한 단계 안의 글자 묶음이고 `**`는 여러 단계다. 덱 폴더 읽기는 점으로 시작하는 항목 가운데 이 파일과
계획 파일, 덱 용어집(`.typeslides/glossary.json`)만 읽고, 빌드는 덱 파일에서 설정을 읽는다. `.typeslides/skills/<이름>/SKILL.md`는 편집기가 에이전트에
보내는 덱의 skill을 두는 폴더이고 빌드와 덱 폴더 읽기는 읽지 않는다. 읽을 수 없는 설정 파일은 그 파일 위치의 `value-invalid`다.
`lint.libraryFirstResidue`는 `library-first`가 수정안을 제시하는 잔여 크기의 비율이고 기본값은 0.5다.
`review.kept`는 작성자가 남기기로 한 검토 진단의 목록이다. 항목마다 코드(`code`), 모듈 하나의 덱 상대
경로(`file`), 사유(`reason`)를 둔다. 그 모듈에서 쓴 요소, 또는 그 모듈에서 호출한 컴포넌트가 만든 요소에
그 코드의 진단이 나오면 `review`는 그 진단을 정보 심각도로 낮추고 메시지에 사유를 붙인다. 배치 보고는
낮춘 진단이 나온 요소에 `kept-warning` 렌더 사유를 붙인다(「렌더가 필요한 때」). 진단을 한꺼번에
남기지 않도록 `file`은 와일드카드(`*`, `?`)를 받지 않고, 와일드카드가 있는 설정 파일은 `value-invalid`다.

| 키 | 값 | 읽는 진단 |
| --- | --- | --- |
| `minFontSize` | 최소 글자 크기 | `density` |
| `maxLines` | 개체 틀당 최대 줄 수 | `density` |
| `overlap` | 겹침 허용 길이. 두 요소의 겹친 너비와 높이가 모두 이 길이를 넘을 때만 보고한다 | `layout-overlap` |
| `contrast.normal`, `contrast.large` | 대비율 문턱. 기본값 4.5와 3.0 | `contrast-low`, `contrast-theme-slot` |
| `contrast.largeSize`, `contrast.largeBoldSize` | 큰 텍스트로 보는 적용 크기. 기본값 18pt와 굵게 쓴 14pt | `contrast-low` |
| `cjkLetterSpacing` | 적용 크기에 대한 자간의 최대 비율 | `letter-spacing-cjk` |
| `linePitchMin` | 적용 크기에 대한 측정 줄 간격의 최소 비율 | `line-pitch-tight` |
| `alignmentTolerance` | 가장자리를 같은 정렬로 보는 최대 거리 | `alignment-drift` |
| `typography.roles` | 글자 크기 단계 이름 → 글자 크기와 테마 글꼴 슬롯(제목 또는 본문) | `size-unanchored` |
| `typography.sparseAllowance` | 역할에 맞지 않는 같은 크기를 덱에서 허용하는 횟수 | `size-unanchored` |
| `spacing` | 간격 토큰 이름 → 길이 | 없음 |
| `repetition.runLength` | `repetition-run`을 내는 연속 슬라이드 수 | `repetition-run` |
| `rhythm.breathing.maxLines`, `rhythm.breathing.maxGroups` | `breathing` 슬라이드의 최대 줄 수와 최상위 묶음 수 | `rhythm-breathing-dense` |

**글자 크기 단계**(text role)는 개체 틀 스타일 밖에서 덱이 쓰는 이름 있는 글자 크기(`kpi`, `annotation`,
`footnote`, `quote`)다. 크기 prop은 단위 문자열만 받으므로, 작성자는 단계의 크기를 덱의 `styles.ts`에
리터럴 상수로 쓰고(가져오기의 R12가 만드는 것과 같은 형태, [import-restructuring.md](import-restructuring.md)
「R12. 공유 스타일」) 그 상수를 prop에 쓴다. `size-unanchored`는 이름이 아니라 값을 비교하므로, 단계의
크기와 같은 리터럴을 직접 써도 맞는 것으로 본다. **간격 토큰**(spacing token)은 여백, 묶음 사이 간격,
열 사이 간격처럼 PPTX에 슬롯이 없는 길이이고, 같은 방식으로 `styles.ts`의 상수가 된다. 색과 글꼴은
PPTX에 남는 테마 값이므로 덱 정책에 두지 않는다.

### 문서 변수

문서 변수(document variable)는 발표일, 고객 이름처럼 덱 여러 곳에 같은 값이 들어가는 글자나 숫자를 한 곳에서
정하는 이름 있는 값이다. 덱 설정 파일의 `variables`가 변수 모듈의 덱 상대 경로를 정하고, 그 모듈이 내보내는
`const` 하나가 변수 하나다.

```ts
/** @variable {"label":"발표일","kind":"date","format":"yyyy년 M월 d일","date":"2026-10-17"} */
export const balpyoil = "2026년 10월 17일";
/** @variable {"label":"고객 이름","kind":"text"} */
export const gogaekIreum = "한빛상사";
```

- 변수 모듈은 글자나 숫자 리터럴로 초기화한 `export const`만 둔다. 다른 선언, 계산식, `import`가 있으면 그
  위치의 `value-invalid`다. 빌드는 이 리터럴만 읽는다.
- 슬라이드와 컴포넌트는 변수를 `import`해 글자나 prop 값으로 쓴다(`{balpyoil}`). 값의 출처 질의는 변수 모듈의
  리터럴을 돌려주고, 쓰인 곳은 언어 서버의 참조 찾기로 찾는다.
- `@variable` 주석은 표시 이름(`label`), 종류(`text` · `date` · `number`), 날짜 변수의 표시 형식(`format`)과
  원래 날짜(`date`)를 담는다. 빌드는 주석을 읽지 않는다. 날짜 변수의 값은 원래 날짜를 표시 형식으로 쓴 글자이고,
  날짜나 형식을 바꾸는 도구가 값을 다시 쓴다.
- `variables` 키가 없으면 문서 변수가 없는 덱이다. 키가 가리키는 모듈이 없으면 설정 파일의 그 키 위치에
  `value-invalid`를 낸다. 변수를 처음 만드는 도구가 모듈과 키를 함께 쓴다.

## 계획 파일

계획 파일(plan file)은 덱을 쓰기 전에 작성 스킬이 정한 덱의 개요와 슬라이드별 개요를 담는다. 위치는
`<덱>/.typeslides/plan.json`이고 덱 폴더에 커밋한다. 덱 폴더를 읽으면 계획 파일도 덱 설정 파일과
함께 덱 파일에 포함된다. 그래서 덱 파일을 받는 `validate`, `apply_edit`, `describe_deck`이 같은 계획 파일을 읽고,
`apply_edit`의 원문 편집으로 계획 파일을 고칠 수 있다. 빌드는 모듈과 자산만 읽으므로 계획 파일은 덱의
모델에 들어가지 않고 PPTX에도 쓰이지 않는다. 형식은 registry가 생성하는 `catalog/plan.schema.json`이다.

**덱 개요**

| 필드 | 내용 |
| --- | --- |
| `audience` | 청중 |
| `purpose` | 덱이 청중에게서 얻으려는 것(결정, 보고, 설명, 설득 등) |
| `outcome` | 발표 뒤 청중이 할 수 있거나 정하는 것 |
| `coreMessage` | 덱 전체의 핵심 메시지 한 문장 |
| `delivery` | 전달 상황: `presented`(발표) · `read`(읽기 자료) · `video`(영상) |
| `readingMode` | `text` · `balanced` · `presentation`. 슬라이드에 담을 양과 발표자 노트에 둘 양을 정한다 |

덱 개요의 필드는 모두 필수다. **슬라이드별 개요**는 계획한 순서대로 둔 목록(`slides`)이고, 항목마다 다음
필드를 둔다. `key`, `title`, `coreMessage`가 필수이고, 계획 파일은 표에 없는 필드를 받지 않는다.

| 필드 | 내용 |
| --- | --- |
| `key` | 슬라이드 키 |
| `title` | 계획한 제목 |
| `audienceMove` | 이 슬라이드 앞과 뒤의 청중 상태: `{ before, after }` |
| `coreMessage` | 이 슬라이드의 주장 한 문장 |
| `relationships` | 내용 단위와 그 관계: `order` · `link` · `parent` · `membership` · `contrast` · `overlap`을 `{ relation, units }`(내용 단위 둘 이상)의 목록으로 쓰거나, 관계가 없으면 `"none"`을 쓴다. 도형 이름을 쓰지 않는다. 관계 도식 컴포넌트의 계약이 같은 관계 목록을 쓴다([component-model.md](component-model.md) 「역할 어휘」) |
| `rhythm` | `anchor`(표지, 섹션 구분, 목차, 마무리) · `dense`(기본) · `breathing`(밀도를 낮춘 쉼) |
| `intent` | 고른 패턴 의도(「슬라이드 패턴」) |
| `pattern` | 고른 패턴 아이디. 빌더는 돌려주기만 하고 검사하지 않는다 |

빌더는 `validate`와 `apply_edit`에서 계획 파일을 스키마로 검사하고(`plan-invalid`), 빌드한 덱과
대조한다(`plan-slide-missing`, `plan-slide-unplanned`, `plan-title-mismatch`). `plan-slide-missing`은 계획
파일에서 그 슬라이드의 `key` 값 위치에, 나머지 둘은 슬라이드를 쓴 위치에 놓는다. 계획과 순서가 다른 덱에서는 옮기면 계획의
순서가 되는 슬라이드 가운데 가장 적은 수만 `plan-slide-missing`으로 알리고, 요소에 그 슬라이드를, 기대한 값에
앞뒤가 뒤바뀐 이웃 슬라이드의 키를 적는다. 덱에 없는 슬라이드의 기대한 값은 덱의 슬라이드 키다. 제목은 줄바꿈을 포함한
공백의 연속을 한 칸으로 줄이고 양 끝 공백을 뺀 뒤 비교한다. 대조 진단은 경고다. 계획한
슬라이드를 하나씩 쓰는 동안 아직 쓰지 않은 슬라이드가 덱에 없는 것은 정상이고, 경고는 `apply_edit`을
막지 않는다. `plan-invalid`는 오류이므로, 계획 파일이 깨진 뒤의 `apply_edit`은 계획 파일을 고칠 때까지
거부된다. `describe_deck`은 계획 파일의 내용과 대조 결과를 덱 맥락과 함께 돌려준다.

## 배치 보고와 차이 보고

**배치 보고**(layout report)는 도형 트리의 모든 요소를 담는다. 배치에 참여하지 않고 `frame`으로 놓은
텍스트 상자와 상속한 위치에 놓인 개체 틀도 최종 상자에서 텍스트를 측정한다. 요소마다 다음을 준다.

| 항목 | 내용 |
| --- | --- |
| 식별 | 키, 컴포넌트, 원문 위치 |
| 상자 | 작성 단위와 EMU의 상자, 텍스트 사각형 |
| 텍스트 | 텍스트 앞부분(공백의 연속을 한 칸으로 줄인 앞 40자), 줄 수, 상자의 수용 줄 수, 넘친 줄 수 |
| 글자 크기 | 작성한 크기, 적용 크기, 자동 맞춤을 적용한 크기, 들어맞는 가장 큰 크기(넘치는 텍스트에만 준다. 측정기로 0.1pt 단위 이분 탐색) |
| 배치 | 무엇이 상자를 정했는지: 배치(`Box`나 항목 props, 두 도형을 잇는 연결선의 경로), 요소의 `frame`, 개체 틀이 상속한 위치 |
| 글꼴 | 측정에 쓴 글꼴과 대체 글꼴 |
| 겹침 | 겹치는 요소와 겹친 너비 · 높이 |
| 슬라이드 밖 | 벗어난 가장자리와 거리 |

넘침, 겹침, 슬라이드 밖 판정은 모든 도형에 적용한다. 상자의 수용 줄 수는 텍스트 사각형의 높이 안에서
끝나는 줄의 수이고, 첫 줄의 위에서부터 1px 오차로 센다. 넘침은 필요한 줄 수가 수용 줄 수보다 많을 때다.
겹침은 작성자가 지정한 쌍(`Box group`, 배경으로 표시한 도형, 텍스트 없는 장식을 완전히 덮는 도형)을 빼고
보고한다. 배경 표시는 PowerPoint의 「장식용으로 표시」가 쓰는 `adec:decorative`(값 1)를 요소의 `cNvPr` 확장
목록에 둔 것이다. 슬라이드 밖은 최종 상자를 `sldSz`와 비교해 판정한다. 글꼴 대체는 배치와 검토가 텍스트를 측정할
때 다른 글꼴이 답한 글꼴 이름마다 판정한다. 추출한 글꼴 측정값 표(`typecore-font`의
`data/extracted-metrics.tsv`)에 그 글꼴의 행이 있으면 텍스트를 그 행의 너비로 다시 측정하고, 텍스트를 그리는
글꼴로 잰 줄바꿈과 비교한다. 행에는 커닝 정보가 없으므로 양쪽 모두 커닝 없이 잰다. 줄이 끊기는 위치가 다른 요소마다
오류를 내고, 어느 요소에서도 같으면 덱 수준 경고 하나를 낸다. 표에 행이 없는 글꼴은 다시 측정할 수 없으므로
경고로 남는다.

**차이 보고**(diff report)는 직전에 받아들인 빌드와 비교해 기록이 바뀐 요소, 더하거나 지운 키, 새로
열리거나 닫힌 진단을 담는다. 요소는 슬라이드 키와 JSX 요소 경로로 식별한다. 요소 경로는 루트부터 그 요소까지
놓인 요소의 키를 담으므로, 요소 하나를 끼워 넣어도 키가 있는 뒤의 요소는 바뀐 것으로 보이지 않는다. 키가 없는 형제
요소는 순번으로 식별하므로 끼워 넣은 요소 뒤의 순번이 바뀐다. 원문 위치와 도형 트리 위치는 끼워 넣기로
바뀌므로 비교하지 않는다. 진단은 `apply_edit`의 진단 같음(「편집 검사」)으로 대조한다. 에이전트는 전체
보고 대신 차이 보고로 편집 결과를 확인한다.

**같은 원인의 진단은 묶어 보고한다.** 차이 보고는 같은 코드이고 `call_stack`의 가장 안쪽 호출 위치가 같은
진단이 둘 이상이면 한 묶음으로 보이고, 그 정의 위치와 진단 수를 적는다. 같은 호출 위치에서 나온 진단은 슬라이드를
하나씩 고치지 않고 그 작성자 컴포넌트나 스타일 상수를 한 번 고쳐 닫을 수 있기 때문이다.

에이전트에게 주지 않는 것은 작성 단위 없는 EMU 값, 차이 보고가 있을 때의 전체 보고, 수치가 모두 통과할
때의 렌더 그림이다.

### 구조 지문

배치 보고는 슬라이드마다 구조 지문(structure fingerprint)과 구성 수를 덧붙인다. 둘 다 빌드한 모델에서
계산한다.

| 항목 | 내용 |
| --- | --- |
| 구조 지문 | 최상위 배치 구조(슬라이드 루트와 최상위 `Box`의 방향, 그리드 트랙 수, 직계 자식 수), 쓴 라이브러리 컴포넌트 이름의 집합, 채운 개체 틀의 `type` 목록. 이 값들의 해시를 함께 준다 |
| 구성 수 | 라이브러리 컴포넌트별 개수, 프리셋 도형 이름별 개수, 연결선, 차트, 표, 그림의 개수, 텍스트 줄 수 합, 최상위 묶음 수 |

덱 요약은 구조 지문이 같은 연속 슬라이드의 구간과 구성 수의 합을 준다. `repetition-run`은 지문 해시가
같은 슬라이드가 `repetition.runLength` 이상 이어질 때 그 구간의 첫 슬라이드에 내고, 계획 파일에 리듬이
있으면 리듬도 같은 구간만 센다. `rhythm-breathing-dense`는 계획의 리듬이 `breathing`인 슬라이드의 텍스트
줄 수 합이나 최상위 묶음 수가 덱 정책을 넘을 때 낸다. 최상위 묶음은 슬라이드 도형 트리의 직계 요소에서
제목 개체 틀을 뺀 것이다. 지문의 해시는 지문을 한 줄로 쓴 글자열의 FNV-1a 64비트 해시이고,
`typeslides-doc`의 `structure_fingerprints`가 슬라이드마다 돌려준다.

### 렌더가 필요한 때

렌더 조건은 빌더가 공개하는 조건과 작성 스킬이 정하는 조건으로 나눈다. 렌더는 수치 검사를 대신하지
않는다.

**빌더가 공개하는 조건**: 배치 보고는 다음 조건에 맞는 요소에 렌더 사유(`render_reasons`)를 붙이고,
슬라이드마다 사유가 있는 요소 수를 준다.

| 사유 | 조건 |
| --- | --- |
| `chart` | 차트, 확장 차트 |
| `smartart` | SmartArt |
| `picture-effect` | 자르기나 효과가 있는 그림 |
| `transform` | 회전하거나 뒤집은 도형 |
| `kept-warning` | 작성자가 남기기로 한 경고: `Box group`이나 배경 표시로 허용해 겹친 요소, `review.kept`가 정보로 낮춘 진단이 나온 요소(`layout-overlap`은 겹친 요소 모두, `layout-items-overflow`와 `layout-items-shrunk`는 공간이 모자란 항목 모두) |
| `background-not-solid` | 그라데이션, 그림, 무늬 위의 텍스트. 대비를 계산할 수 없다(「시각 검토 진단」) |

**작성 스킬이 정하는 조건**: 렌더 사유가 있는 요소 가운데 무엇을 렌더할지, 덱에서 처음 쓰는 패턴의
확인, 평가에서 사람이 점수를 매기는 마지막 확인, 렌더 전용 검토 목록(「빌더와 스킬의 경계」).

## 언어 서버

### 배치와 역할

| 부분 | 위치 | 이유 |
| --- | --- | --- |
| 메타데이터, 자식 규칙, 카탈로그 생성 | `typeslides-registry` | 정의가 한 곳에 있다 |
| 진단 레코드 | `typeslides-registry`(타입), registry와 `typeslides-doc`이 채운다 | 거부하는 모든 단계가 만든다 |
| 원문 범위, 요소 경로, oxc 구조 색인, 텍스트 편집 | `typecore-author` | oxc 파싱과 원문 패치를 맡는다 |
| 질의: 위치별 허용 자식, 완성 항목, 덱 맥락, 배치 보고, 진단 위치 변환, 수정안 | `typeslides-lang` | `lsp-server`와 `lsp-types`에 의존하지 않고 wasm으로 빌드된다. `typeslides lsp`, `typeslides-mcp`, 편집기 UI가 같은 구현을 쓴다 |
| 표준 입출력 LSP 전송 | `apps/cli`의 `typeslides lsp`(`lsp-server`, `lsp-types`) | 네이티브 전용. 동기 메시지 루프 하나와 덱마다 빌드 작업 스레드 하나로 충분하므로 비동기 런타임을 쓰지 않는다 |
| 메모리 채널 LSP 전송 | `typecore-lsp`의 메시지 루프를 `lsp-server`의 메모리 연결로 실행 | 같은 프로세스 안에서 요청과 응답을 주고받는다. 프로토콜 시험과, 같은 프로세스에서 LSP 클라이언트로 연결하는 네이티브 프로그램이 쓴다. 덱 폴더 읽기와 슬라이드 그리기는 전송 계층이 `Host`로 넘긴다 |

`typeslides-lang`은 `typeslides-doc`, `typecore-author`, `typeslides-author`, `typeslides-registry`에 의존하고, 의존
방향에서 `doc`과 `session` 사이에 놓인다. `session`은 이 크레이트에 의존하지 않는다.

`typeslides lsp`는 tsserver와 함께 실행하는 별도 언어 서버다. tsserver는 식별자, import, prop 이름, 열거값,
단위, 타입 오류, prop 설명을 맡고, `typeslides lsp`는 JSX 자식 위치와 덱에 따라 정해지는 prop 값과 빌드
진단을 맡는다. TypeScript 플러그인으로 만들지 않는 이유는 다음과 같다. 자식 규칙, 덱 맥락, 빌드는
Rust에 있어 tsserver 프로세스 안에서 돌리려면 파이프라인 전체를 wasm으로 넣어야 한다. 플러그인은
tsserver를 쓰는 편집기에서만 돌고 `tsc`, CLI, MCP에서는 돌지 않는다. 배치, 글꼴, 개체 틀 진단은 평가가
필요한데 tsserver에는 평가할 곳이 없다.

**`typeslides lsp`는 파일을 쓰지 않는다.** 수정안과 이름 바꾸기는 모두 `WorkspaceEdit`으로 클라이언트에
돌려주고, 클라이언트가 쓴다. 덱을 소유한 프로세스는 파일 감시로 변경을 받는다. `typeslides types` 같은 생성도
클라이언트가 명령으로 실행한다.

### 문서 모델

**언어 서버는 분석용 사본을 평가한다.** 분석용 사본은 디스크 파일 위에 저장하지 않은 버퍼를 덮어
평가한 읽기 전용 모델이고, 다른 읽는 쪽에 제공하지 않으며 쓰지 않는다. 이는 「모델 소유자는 Rust
프로세스 하나다」([architecture.md](architecture.md) 「설계 원칙」)의 예외다. 언어 서버는 파일을 쓰지
않으므로 덱의 쓰기 주체는 여전히 하나다.

**질의는 덱 상태를 입력으로 받는다.** `typeslides-lang`의 질의 함수는 덱 상태를 직접 만들지 않는다.

| 입력 | 쓰는 곳 | 빌드 |
| --- | --- | --- |
| 분석용 사본 | `typeslides lsp`, CLI, MCP 서버 | `typeslides-lang`이 디스크 파일과 열린 버퍼로 직접 평가한다 |
| 소유자의 빌드 | 데스크톱 편집기와 웹 편집기 | 덱을 소유한 `typeslides-session`이 이미 만든 최신 빌드(`typeslides-doc`의 빌드 결과와 노드 트리, 진단, 덱 맥락)를 그대로 넘긴다. 같은 덱을 두 번 빌드하지 않는다 |

어느 입력이든 같은 질의 함수가 처리하고, 같은 덱 상태면 결과도 같다. `typeslides-lang`은 `typeslides-doc`의 타입만 받으므로
`session`에 의존하지 않고, 편집기는 `typeslides-session`과 `typeslides-lang`을 함께 쓴다. 편집기 안에서는 분석용 사본이 없으므로
모델 소유자 원칙의 예외도 쓰지 않는다.

- **덱 루트**: `deck.tsx`가 있는 가장 가까운 상위 폴더. 작업 공간에 덱이 여럿이면 루트마다 덱 상태를
  따로 둔다.
- **파일**: 덱 폴더를 한 번 읽고 `workspace/didChangeWatchedFiles`로 갱신하며, 열린 버퍼를 그 위에
  덮는다. 미디어 파일은 빌드가 필요로 할 때 읽고 빌드가 끝나면 놓는다.
- **파일마다**: 텍스트, 버전, 줄 색인(UTF-8 오프셋, UTF-16 열), oxc 파싱 한 번으로 만든 **구조 색인**.
  구조 색인은 모든 JSX 요소의 바이트 범위, 태그 범위, 속성 범위, 자식 범위, 자식으로 담은 요소, 태그가
  가리키는 import 바인딩, 함수 컴포넌트 안의 `{children}` 식 범위를 담는다(`typecore-author`의
  `index`). 어디에도 바인딩되지 않은 대문자 태그는 JSX 런타임이 이름 문자열로 받아 등록된 컴포넌트로
  해석하므로, 색인도 그 이름이 등록된 컴포넌트이면 그 컴포넌트로 기록한다(`import` 없이 쓴 `<R>`). 요소 경로는 담지 않는다. 경로는 평가한 트리에서만 정해지므로 서버는 요소의 시작 위치로 마지막
  빌드의 노드를 찾아 그 경로를 쓴다. 파싱되지 않는 텍스트에는 마지막으로 파싱한 구조 색인을 그 뒤의
  편집만큼 옮겨 쓰고, 편집이 걸친 요소는 뺀다.
- **덱마다**: 마지막 빌드의 진단과, 마지막으로 성공한 빌드의 평가한 노드 트리, 배치 보고, 덱
  맥락(슬라이드 크기, 테마 색과 글꼴, 마스터와 슬라이드 레이아웃과 개체 틀, 슬라이드 키, 파트별 도형 키).
  진단은 마지막 빌드의 것을 보이고, 완성, 설명, 정의로 이동, 이름 바꾸기, 인레이 힌트, `describeDeck`,
  `layoutReport`는 마지막으로 성공한 빌드로 답한다. 덱 맥락의 원문 위치는 평가한 트리의 노드에서 읽는다.

**위치**: 언어 서버는 `positionEncoding`을 협상하고 `utf-16`을 고른다. 원문 위치의 열이 UTF-16 코드
단위이므로 `Source`는 줄과 열에서 1을 빼 LSP 위치가 된다. 서버는 `Source`의 시작 위치에 있는 요소를
구조 색인에서 다시 찾아 전체 범위, 밑줄을 그을 태그 범위, 수정안을 적용할 속성 범위를 얻는다. 빌드 뒤에
파일이 바뀌었으면 그 사이의 텍스트 변경으로 위치를 옮기고, 요소가 사라진 진단은 버린다.

### 처리 순서

```
didChange(파일, 버전)
  ├─ 동기: 텍스트에 변경 적용, 그 파일만 oxc로 다시 파싱(구조 색인)            [A 종류]
  │        파싱의 문법 진단을 바로 보낸다
  └─ 150 ms 동안 변경이 없으면 덱 빌드 예약                                  [C 종류]
       덱마다 작업 스레드 하나. 시작하기 전에 새 편집이 오면 그 빌드는 시작하지 않는다
       바뀐 모듈만 변환(나머지는 내용 해시로 캐시)
       → 평가(QuickJS) → build_deck(registry 진단)
       → 배치(배치 보고) → 덱 맥락
       → 슬라이드 읽기 한 번으로 검토, 배치 보고, 덱 맥락
       → 진단과 배치를 현재 위치로 옮김 → publishDiagnostics → typeslides/built
```

- **캐럿의 부모**: 구조 색인에서 자식 범위가 캐럿을 담는 가장 안쪽 JSX 요소다. 프래그먼트와 `{...}` 식을
  건너 보므로 `{items.map(i => <P/>)}` 안에서도 감싼 요소가 부모다. prop 값으로 넘긴 요소
  (`icon={<Shape/>}`)에는 부모 컴포넌트가 없고, 서버는 답하지 않으며 tsserver가 답한다.
- **태그의 컴포넌트**: 파일의 import 바인딩(oxc semantic)으로 정한다. `@typeslides/components`나 그 하위
  경로에서 가져온 이름은 가져온 이름으로 정하므로 `import { Shape as S }`도 맞게 정한다. 덱 안의 함수
  컴포넌트는 본문이 JSX 요소 하나를 돌려주면 그 루트 요소로 정하고, `children` 인자는 본문의 `{children}`
  식 하나의 부모가 받는 것을 받는다. 그 밖은 **불투명**으로 두고 자식 목록을 내지 않으며, 완성의
  `isIncomplete`와 `typeslides/allowedChildren`의 `reason`에 그 사실을 적는다.
- **자식 규칙**: `Registry::children_of(컴포넌트)`로 받는 집합을 구하고, 이미 있는 형제가 채운 단일 필드는
  목록에서 뺀다.

**증분 경로는 슬라이드 단위 메모이제이션이다.** 변환 결과는 내용 해시로 캐시하고, 평가는 덱 전체로
한다. 평가한 트리가 이전 빌드와 같고 모듈이 아닌 파일이 바뀌지 않았으면 이전 빌드를 그대로 돌려준다.
`build_deck`은 이전 빌드의 슬라이드를 받아, 확장한 노드 부분 트리, 순서, 슬라이드 레이아웃의 슬라이드
루트 컨테이너 props, 보존 파일이 같은 슬라이드를 다시 만들지 않고 가져온다. 슬라이드가 덱 전체에 번호를
매기는 파트(차트, 확장 차트, 다이어그램, 태그 목록)에 더한 것은 슬라이드와 함께 보관한다. 슬라이드를
가져올 때 그 파트를 앞선 슬라이드의 파트 뒤에 다시 더하고, 슬라이드의 참조 번호를 파트 번호가 바뀐 만큼
고친다. 메모 작성자는 슬라이드가 요청한 순서대로 다시 요청하고, 이전 메모는 작성자 번호와 순번을 다시
받는다. 파트 번호가 바뀌었을 때 슬라이드에 진단이 있거나(키가 없는 파트는 진단에 번호로 적힌다) 노드가 파트를
번호로 적으면(`chart:2`) 그 슬라이드는 다시 만든다. 배치는 덱 전체로 한다. 글꼴 대체 보고에는 파트를 배치한 순서대로 첫 기록만 남으므로, 파트 하나의 배치를
가져오면 보고가 전체 빌드와 달라진다. 이 함수(`Memo`)는 `typeslides-doc`에 두고 편집기의 빠른 경로도 같은
함수를 쓴다([architecture.md](architecture.md) 「설계 원칙」). 언어 서버는 `typeslides-lang`의
`Analyser`로 빌드한다. `Analyser`는 `Memo`로 빌드하고, 검토 진단, 배치 보고, 덱 맥락을 빌드한 덱의
슬라이드를 한 번 읽은 결과(`typeslides-doc`의 `Inventory`)로 함께 계산한다. 슬라이드 읽기는 모든 텍스트를
측정하므로 분석의 비용은 대부분 이 읽기다. 슬라이드 읽기는 슬라이드마다 측정한 텍스트와 그 측정이 물은 글꼴
응답을 보관하고(`InventoryCache`), 슬라이드 내용과 마스터, 프레젠테이션, 프레젠테이션 관계, 앱 글꼴이 같으면 그
슬라이드를 다시 측정하지 않는다. 텍스트마다 측정 결과, 글꼴 응답, 대체된 글꼴의 추출 표 행이 준 줄도 측정에 쓰는
값(상속 값을 적용한 텍스트 본문, 자동 맞춤, 도형, 상자 크기, 테마의 스크립트 글꼴)의 해시로 보관한다(`TextCache`).
그래서 모든 슬라이드에 있는 컴포넌트를 고치면 모든 슬라이드를 다시 읽지만, 측정은 바뀐 텍스트만 하고 여러
슬라이드에 같은 텍스트가 있으면 한 번만 잰다. 텍스트마다 측정 문맥을 따로 두므로 한 텍스트의 글꼴 응답은 어느
텍스트가 먼저 물었는지와 관계없이 같고, 슬라이드의 응답은 텍스트별 응답을 읽은 순서로 합친 것이며, 글꼴 대체
보고는 슬라이드별 응답을 슬라이드 순서로 합친 것이다. 추출 표의 행으로 다시 재는 일은 그 글꼴을 물은 슬라이드의
텍스트만, 그 글꼴의 행으로만 한다. 캐시에 없는 텍스트는 먼저 모은 뒤 여러 스레드에서 나눠 잰다. 스레드마다
글꼴 체인과 보고를 따로 두고 결과는 텍스트 키로 보관하므로, 어느 스레드가 먼저 끝나든 결과와 글꼴 응답은 차례로
잰 것과 같다. 스레드 수는 코어 수와 8 가운데 작은 값이다. 편집 뒤 분석은 바뀐 텍스트만 측정한다. 모든 슬라이드를 읽고 나면 그 읽기가
쓰지 않은 텍스트는 버린다. `typeslides check`, `typeslides layout`, `typeslides describe`, `typeslides watch`는 텍스트 측정을 덱 폴더의 `.typeslides/measures.json`에 남기고 다음 실행에서
다시 쓴다([deck-inputs.md](deck-inputs.md) 「덱 파일」). 마스터와 슬라이드 레이아웃 개체 틀의 수용량 측정은
마스터, 프레젠테이션, 슬라이드의 한글 유무, 앱 글꼴이 같으면 다시 하지 않는다(`MeasureCache`). 모듈이 아닌
파일이 바뀌면 `MeasureCache`와 `InventoryCache`를 모두 비운다. 글꼴은 프로세스마다 한 번 읽는다. 단계 안에서 빌드를 취소하지 않으므로, 시작한
빌드는 끝까지 실행하고 그 결과를 보낸 뒤 다음 빌드를 시작한다.

앱이 슬라이드 하나에서 넘친 텍스트를 표시할 때는 `slide_overflows`로 그 슬라이드만 읽는다. 결과에는 넘친
텍스트마다 상자, 회전, 넘친 길이, 줄이 상자의 위쪽과 아래쪽으로 벗어난 길이를 담고, 덱 설정의 `review.kept`에
적은 넘침은 뺀다. 측정값은 호출하는 쪽이 보관하는 `InventoryCache`에서 먼저 찾고, 없는 텍스트만 잰다. 덱의
`fonts/`에 있는 글꼴이 바뀌면 호출하는 쪽이 캐시를 비운다.

### 지연 예산

| 종류 | 요청 | 작업 | 목표 |
| --- | --- | --- | --- |
| A | 완성, 시그니처 도움말, 문서 구조, `allowedChildren`, 접기 | 파일 하나의 oxc 파싱과 registry 조회 | 입력 뒤 p95 30 ms 이하 |
| B | 설명 보강, 정의로 이동, 덱 값 완성(`layout`, `idx`, 키, 글꼴) | A에 마지막 빌드의 덱 맥락 조회를 더함 | p95 30 ms 이하 |
| C | 편집 뒤 진단, 인레이 힌트, `layoutReport`, `describeDeck` | 전체 빌드 | 슬라이드 10장 덱에서 마지막 입력 뒤 1초 안에 표시 |

C 종류는 A와 B를 막지 않는다. 빌드가 실행되는 동안 서버는 마지막 스냅샷으로 요청에 답한다. 전체 빌드만으로
1초를 넘으면 슬라이드 단위 메모이제이션을 언어 서버의 첫 판에 넣는다. `testing/lsp/latency.py`가 `typeslides lsp`를
표준 입출력으로 실행해 A, B, C 종류의 시간을 측정한다.

**메모리**: 덱마다 파일 텍스트, 구조 색인, 마지막 빌드와 평가 트리, 덱 맥락만 보유한다. 미디어와 그림은
빌드가 필요로 할 때 읽고 놓으며, 글꼴은 프로세스마다 한 번 읽는다. 세션은 모듈 원문을 모두 보유하고,
모듈이 아닌 파일은 빌드와 공유하는 자산 저장소에 두며(`typeslides_doc::Sources`), 빌드할 때마다 상한
(`ASSET_BUDGET`)을 넘는 바이트를 덱 파일과 두 빌드 사본에서 함께 해제한다. 덱을 열고 빌드가 따르는 편집을 K번
적용한 뒤 보유 할당 수가 일정한지 시험한다. 할당 수는 `testing/alloc-count`의 전역 할당자가 센다. 열린 파일의
편집 기록은 마지막으로 성공한 빌드 뒤의 것만 두고, 덱이 빌드되지 않은 채 편집이 4,096개를 넘으면 마지막으로
성공한 빌드를 버리고 마지막 빌드로 답한다. 차이 보고를 위한 배치 보고는 마지막 빌드 8개만 둔다.

### 기능과 데이터 출처

| 기능 | 답 | 데이터 출처 |
| --- | --- | --- |
| 완성, 자식 위치(`<` 뒤나 태그 사이) | 부모가 받는 컴포넌트에서 채운 단일 슬롯을 뺀 목록. 작성 계층, 기본 계층, 보존 계층 순(`sortText`). 항목마다 필수 props를 채우는 스니펫과 import 편집(`additionalTextEdits`) | 구조 색인, `children_of`, 메타데이터의 계층과 필수 props |
| 완성, 덱에 따라 정해지는 prop 값 | `Slide layout=`의 슬라이드 레이아웃 아이디, `Placeholder type=`과 `idx=`의 그 슬라이드 레이아웃 개체 틀, 효과 `target=`과 항목 `anchor=`의 파트 안 키, 테마 글꼴(`+mj-lt`, `+mn-lt`)과 앱 글꼴, 테마 색 이름과 그 16진 값 | 덱 맥락, `PropMeta`의 덱 값 출처 |
| 그 밖의 완성 | 답하지 않는다. tsserver가 prop 이름, 열거값, 단위를 `index.d.ts`에서 완성한다 | |
| 설명 | 컴포넌트의 한 줄 설명과 쓰는 상황은 tsserver의 JSDoc. `typeslides lsp`는 빌드 결과를 더한다: 작성 단위의 상자, 줄 수, 넘침, 상속한 값과 그 값을 정한 파트(「크기 28pt, 슬라이드 레이아웃 『제목 및 내용』 본문에서」) | 마지막 빌드, 모델 상속 |
| 시그니처 도움말 | props 객체 리터럴(`spPr={{ ln: { ... } }}`) 안에서 그 객체 타입의 필드와 단위. 쓰고 있는 필드를 활성 매개변수로 표시하고, 덱의 함수 컴포넌트에는 답하지 않는다 | registry 스키마 대응(`Registry::prop_fields`, `fields_at`). props 인터페이스를 쓰는 필드 목록과 같다 |
| 진단 | 문법 진단(A), registry 진단과 배치 진단(C) | 진단 레코드 |
| 수정안 | 진단 레코드의 `fixes`. `Diagnostic.data`에 싣고 `codeAction/resolve`에서 푼다. 코드 액션의 제목은 수정안의 종류와 값으로 클라이언트의 언어에서 만든다 | 진단 레코드 |
| 인레이 힌트 | 여는 태그 뒤에 `12.0 × 3.2 cm · 3 lines`, 세 번 쓴 작성자 컴포넌트 정의에 `×3` | 원문 위치로 찾은 배치 보고 |
| 정의로 이동 | `layout="..."`에서 그 `<Layout>`으로, `idx={1}`에서 슬라이드 레이아웃의 그 개체 틀로, `{ scheme: "accent1" }`에서 `<Theme>`으로, 효과 `target`과 `anchor`에서 그 키의 요소로 | 덱 맥락의 원문 위치 |
| 문서 구조 | `Presentation` → `Master` → `Layout`, `Section` → `Slide`(키) → 키나 컴포넌트로 표시한 요소 | 파일별 구조 색인, 파일과 슬라이드의 대응 |
| 작업 공간 구조 | 덱 전체의 슬라이드, 슬라이드 레이아웃, 키가 있는 도형 | 덱 맥락 |
| 참조 찾기 | 코드 이름(문서 변수, 덱 컴포넌트, `const`)을 쓴 곳: 그 모듈의 참조와 그 이름을 가져오는 덱 모듈의 가져오기와 참조, 컴포넌트의 닫는 태그. 요청이 원하면 선언도 돌려준다 | 덱 모듈의 원문(`typecore-author`의 `edit::references`, `rename` 연산과 같은 경로) |
| 이름 바꾸기 | 슬라이드 키를 그 슬라이드로 가는 링크(`slide:<키>`), `SlideRef`, 재구성한 쇼, 개요 보기의 슬라이드 목록, 계획 파일의 `key`까지, 도형 키를 같은 파트의 `target`, `trigger`, `anchor`, 연결선의 `from`과 `to`, 원래대로 보존한 타이밍까지, 슬라이드 레이아웃 아이디를 슬라이드까지. 키를 함수 컴포넌트를 쓴 요소에 적었으면 그 요소에서 바꾼다. 그 이름을 리터럴이 아닌 식으로 쓴 곳이 있으면 거부한다. 새 이름에 따옴표나 역슬래시처럼 원문의 구문에 쓰는 문자가 있으면 이스케이프한 문자열로 쓴다. 빈 이름과 다른 레이아웃 · 슬라이드 · 같은 슬라이드의 도형이 이미 쓰는 이름은 거부한다 | 구조 색인과 덱 맥락. `WorkspaceEdit`으로 돌려준다 |
| 코드 렌즈 | `Slide` 위에 `render`와 `layout report` 명령 | 덱 맥락 |

의미 기반 토큰 색은 제공하지 않는다. 코드 색은 tsserver가 칠하고, 계층은 완성 목록에서 보인다.

서버가 직접 만드는 문구(설명의 줄, 인레이 힌트, 코드 렌즈의 제목, 완성 항목의 계층과 남은 개수, 수정안의 제목, 이름 바꾸기를
거절한 이유)는 클라이언트의 언어로 만든다. 언어는 `initialize`의 `locale`에서 읽고, 빌더가 문구를 두지 않은 언어면 영어로 만든다.
문구는 키로 찾는 자원이다. 서버 공통 문구는 `typecore-lsp`의 `strings/<언어>/lsp.ftl`, 프레젠테이션의 문구는 `typeslides-lsp`의
`strings/<언어>/lsp.ftl`, 수정안 종류의 문구는 그 종류를 둔 크레이트의 `strings/<언어>/fixes.ftl`에 둔다. 제품의 훅(설명, 인레이
힌트, 코드 렌즈, 계층 이름)은 문장 대신 메시지와 그 값(`Said`)을 돌려주고, 서버가 클라이언트의 언어로 문구를 만든다. 진단 레코드의
`message`와 프로토콜 오류(잘못된 요청의 이유)는 영어로 남는다.

**사용자 정의 요청**: 응답 JSON은 `typeslides-lang`에 정의한 serde 타입이고, CLI의 `--json` 출력과 MCP
도구의 응답도 같은 타입이다.

| 요청 | 인자 | 결과 |
| --- | --- | --- |
| `typeslides/allowedChildren` | `uri`, `position` | 부모 컴포넌트, 받는 컴포넌트와 그 계층과 남은 개수, 텍스트를 받는지, 불투명이면 `reason` |
| `typeslides/describeDeck` | 덱 루트 | 덱 맥락 |
| `typeslides/layoutReport` | 덱 루트, `slide`(선택), `sinceVersion`(선택) | 배치 보고. `sinceVersion`이 있으면 차이 보고 |
| `typeslides/render` | 슬라이드 키, `png` 또는 `svg`, 배율 | base64 바이트. 덱의 작업 스레드가 마지막으로 성공한 빌드에서 그린다 |
| `typeslides/catalog` | `search` 텍스트나 `name` | 색인 항목이나 카드 하나 |

서버는 빌드의 진단을 보낸 뒤 알림 `typeslides/built`(덱 루트, 빌드가 본 편집 횟수 `version`, 오류 수)를
보낸다. `layoutReport`의 `sinceVersion`은 이 `version`이고, 서버는 마지막 빌드 8개의 배치 보고를 차이
보고를 위해 둔다. 응답과 알림의 JSON 스키마는 `catalog/responses/`의 `children-at`, `render`, `built`다.

이전 이름 `slideglance/`로 시작하는 요청은 한 릴리스 동안 같은 이름의 `typeslides/` 요청으로 답한다. 알림은
`typeslides/built`로만 보낸다. 클라이언트 설정은 `typeslides` 섹션에서 읽고, 그 섹션이 없으면 한 릴리스
동안 `slideglance` 섹션을 읽는다. 진단의 `source`는 `typeslides`다.

### 편집기 연결

- **VS Code 확장**(`editors/vscode`): 작업 공간에 `deck.tsx`가 있으면 활성화하고, `typeslides.path`나
  플랫폼별로 함께 넣은 실행 파일(`bin/<플랫폼>-<아키텍처>/typeslides`)로 `typeslides lsp`를 표준 입출력으로 실행한다. 덱 루트 아래의 `typescriptreact`와 `typescript`
  파일을 맡고, 같은 파일에 tsserver도 그대로 실행한다. 설정은 `typeslides.fonts`(`TYPECORE_FONTS`로
  전달), `typeslides.reportTypeExpressible`, `typeslides.inlayHints.frames`다. `typeslides.`에 없는 키는 한
  릴리스 동안 `slideglance.`에서 읽고, 바꿀 설정 이름을 경고로 알린다. 명령은 캐럿이 놓인
  슬라이드를 WebView에 렌더하기, 배치 보고 보기, `.typeslides/deck.d.ts` 다시 만들기다.
- **다른 편집기**: 클라이언트 코드 없이 표준 입출력 LSP로 연결한다. Neovim은 루트 표시 `deck.tsx`로
  `vim.lsp.start`를 호출하고, Helix는 `languages.toml`에 `tsx`의 두 번째 서버로 두고, Zed는 서버만 선언하는
  확장을 둔다. 코드 렌즈를 뺀 기능은 확장 없이 동작한다.
- **완성 목록의 중복**: tsserver는 `<` 뒤에 범위 안의 식별자를 모두 제시한다. `typeslides lsp`는 받는 컴포넌트를
  `sortText`로 앞에 두고 `detail`에 표시한다. 정적 `child-rules.json`으로 tsserver의 JSX 태그 완성을
  거르는 얇은 tsserver 플러그인은 선택 사항이다.
- **편집기 안의 직접 호출**: 데스크톱 편집기와 웹 편집기는 LSP를 거치지 않고 `typecore-lsp`와
  `typeslides-lsp`의 질의 함수(완성, 설명, 정의로 이동, 이름 바꾸기, 수정안)를 `server` 기능 없이 호출하며,
  입력은 소유자의 빌드다. 소유자는 빌드마다 배치 보고서와 덱 컨텍스트를 만들어 `Snapshot`에 넣거나, 질의에 필요한
  부분만 읽어 건넨다. 뒤의 방식에서 설명은 `hover_place`가 찾은 요소의 슬라이드만 `slides_with_source`와
  `layout_of_built_slides`로 읽어 `HoverPlace::text`에 건네고, 덱이 정하는 완성 값은 `value_asked`가 답한 출처만
  읽어 `values_of`에 건넨다. 결과는 `typeslides lsp`와 같고, `typeslides-lsp`의 `tests/queries.rs`에서 같은
  원문으로 얻은 응답을 비교한다.

### 편집기 원문 창(예정)

편집기는 데스크톱과 웹에서 같은 egui 원문 편집기로 원문을 직접 고친다. 별도 코드 편집기(Monaco)와 LSP
전송 계층은 쓰지 않는다.

- **언어 기능**: 완성, 설명, 정의로 이동, 이름 바꾸기, 수정안, 진단은 「편집기 안의 직접 호출」로
  얻는다. 질의 입력은 소유자의 빌드다.
- **강조**: `typecore-author`의 `SourceMarks`가 모듈을 oxc로 한 번 파싱해 구한 키워드, JSX 태그 이름, prop 이름, 문자열,
  숫자, 주석의 범위를 읽는다. 구조 색인과는 따로 만들고, 구문 오류가 있는 동안에는 마지막으로 구한 범위를 쓴다.
- **타입 검사**: 편집기 안에는 tsserver가 없으므로, VS Code에서 숨기는 `type_expressible` 진단을 원문
  창에서는 표시한다. 식별자, import, 일반 TS 타입 오류는 검사하지 않는다.
- **편집**: 원문 창의 입력, 수정안, 이름 바꾸기는 원문 패치로 `typeslides-session`에 전달하고, 쓰기는
  세션이 맡는다.
- **응답 일치 시험**: 같은 원문으로 얻은 완성, 설명, 진단, 수정안의 결과를 `typeslides lsp`의 응답과 비교하는
  시험을 둔다.

## 편집 검사

`apply_edit`은 새 오류를 만드는 편집과, 작성 모듈에 새 텍스트 넘침을 만드는 편집을 거부한다.

```
apply_edit(edits: SourceEdit[] | AstEdit[], expect?: { slide, keys, content })
 1. AstEdit은 직전 빌드의 평가 트리에서 대상 요소를 찾아 SourceEdit으로 바꾼다
 2. 파일의 메모리 사본에 편집을 적용한다
 3. 변환, 평가, build_deck, 배치를 실행한다(내보내기는 하지 않는다)
 4. 원문 변환, 런타임, registry, 린트 프로파일, 배치, 시각 검토의 진단을 모으고, prop을 가리키는 진단에
    수정안을 붙인다
 5. 직전 빌드에 없던 오류 심각도 진단이 있거나, 작성 모듈에 직전 빌드에 없던 layout-overflow가 있으면
    거부한다. 측정 근거가 Estimate인 layout-overflow로는 거부하지 않고 진단만 돌려준다
 6. expect가 막은 곳에 차이가 있으면 거부한다
 7. 받아들이면 이 편집이 새로 연 진단의 안전 수정안을 판정해 통과한 것을 함께 적용하고, 파일을 쓰고
    차이 보고를 돌려준다. 거부하면 파일을 그대로 두고 진단과 수정안을 돌려준다
```

작성 모듈은 첫 줄에 가져오기 표시가 없고 덱 설정의 경로 규칙이 가져온 모듈로 정하지 않은 모듈이다(「린트
프로파일」). 판정은 편집한 사본의 프로파일로 하고, 가져온 모듈의 넘침은 진단으로만 돌려준다.

진단의 같음은 (코드, 요소의 출처 키, 호출 경로)로 판정하고 메시지나 줄 번호로 판정하지 않는다. 줄이
옮겨져도 진단이 새로 생긴 것으로 보지 않는다. 편집하지 않은 파일에 원래 있던 오류는 막지 않으므로,
가져온 덱도 편집할 수 있다.

**`AstEdit`**: 원문 범위 대신 요소와 prop으로 쓴 편집이다. 대상은 요소 경로(진단의 `element.path`와 같은
문자열)이거나 JSX 요소가 시작하는 파일 · 줄 · 열이다. 값은 prop에 쓰는 TSX 식이다(`"2cm"`,
`{ scheme: "accent1" }`, `12`). `typecore-author`의 `element_at`이 찾은 요소와 특성의 범위로
`SourceEdit`을 만들므로, 바뀐 범위만 고치고 나머지 원문의 형식과 주석은 그대로 둔다. prop 이름은 JSX 속성 이름의 문법에
맞아야 하고(붙임표, 콜론 하나로 붙인 네임스페이스, ASCII 밖의 글자를 쓸 수 있다) 컴포넌트 이름은 대문자로 시작하는 식별자여야 한다.
맞지 않는 이름은 원문에 쓰지 않고 거부한다.

| 연산 | 원문에서 바뀌는 곳 |
| --- | --- |
| `set-prop` | 그 특성 전체. 없으면 태그 이름 뒤에 더한다 |
| `remove-prop` | 그 특성과 앞의 공백 |
| `rename-prop` | 특성 이름 |
| `set-value` | prop 아래 경로(객체 리터럴의 키, 배열 리터럴의 순번)에 쓴 값. 문자열로 쓴 특성(`fill="#1F4E79"`)에 문자열이 아닌 값을 쓰면 중괄호로 감싼다 |
| `wrap` | 요소 앞뒤에 감쌀 컴포넌트의 여는 태그와 닫는 태그 |
| `replace` · `remove` | 요소 전체 |
| `append` | 마지막 자식 뒤. 스스로 닫는 요소는 닫는 태그를 더한다 |

### 원문 편집 연산

아래 연산은 요소와 prop 대신 원문 코드에 하는 일로 쓴 `AstEdit`이다. `typecore-author`의 `edit` 모듈이
바꿀 범위와 글을 원문 패치로 만들고, `typeslides-lang`이 그 패치를 `SourceEdit`으로 바꾼다. 출처를 따라가는
연산(배열의 `map` 대상, prop으로 꺼내기, 참조를 리터럴로 바꾸기, 호출 펼치기)은 직전 빌드의 평가 트리에서
요소 경로로 노드를 찾고 `literal_of`와 같은 경로로 원문을 다시 읽는다. 패치는 바꾸는 범위만 고치므로 나머지
원문의 형식과 주석은 그대로 남는다. 자기 줄에 쓰는 글은 그 줄이 들어가는 위치의 들여쓰기를 따른다.

| 연산 | 원문에서 바뀌는 곳 |
| --- | --- |
| `insert` | 부모 요소의 자식 가운데 `index` 번째(JSX 런타임이 받는 자식으로 센다) 앞, 없으면 마지막 자식 뒤. 형제가 자기 줄에 있으면 새 요소도 자기 줄에 그 들여쓰기로 쓰고, 스스로 닫는 부모는 닫는 태그를 더한다 |
| `move` | 요소를 그 요소만 있던 줄과 함께 지우고, 옮길 부모의 자식 가운데 `index` 번째 앞에 새 형제의 들여쓰기로 쓴다. `index`는 요소를 뺀 뒤의 자식으로 센다. 요소나 조각의 자식이 아닌 요소(조건식이나 `map` 콜백 안)는 옮기지 않는다 |
| `array-add` | 배열 리터럴의 `index` 위치에 값을 넣는다. 값이 없으면 `index` 원소를 복제해 바로 뒤에 넣는다. 구분자는 이웃 원소 사이의 글을 그대로 쓴다 |
| `array-remove` | 원소와 그 뒤의 구분자. 마지막 원소는 앞의 구분자와 함께 지운다 |
| `array-move` | 순서가 바뀌는 위치마다 그 위치로 옮겨 오는 원소를 쓴다. 구분자, 줄바꿈, 주석은 원래 위치에 남는다 |
| `extract-prop` | 노드가 만들어진 함수 컴포넌트 정의 안의 리터럴을 새 매개변수 참조로 바꾸고, 매개변수 패턴에 그 리터럴을 기본값으로 둔 매개변수를 더하고, 노드가 거친 호출에 attribute를 쓴다(값이 없으면 원래 리터럴). 매개변수의 타입 주석이 타입 리터럴이거나 같은 모듈의 인터페이스, 타입 별칭이면 선택 멤버를 더한다. 매개변수가 이름 하나(`props`)면 `{ 새 이름 = 기본값, ...props }`로 바꾼다 |
| `extract-props` | `extract-prop` 여러 개를 변경 하나로 쓴다. 한 함수 컴포넌트에 더하는 매개변수는 매개변수 패턴의 한곳에, 한 호출이 주는 attribute는 그 호출의 한곳에 함께 쓰므로, 하나씩은 쓸 수 있어도 함께는 겹치는 값(매개변수가 없는 컴포넌트의 값 두 개)도 한 번에 꺼낸다. 두 호출로 읽은 같은 리터럴은 첫 값의 이름으로 prop 하나가 되고 호출마다 attribute를 쓴다. 한 호출이 같은 prop에 두 값을 주게 되면 거절한다 |
| `inline-reference` | 요소에 쓴 참조(이름이나 그 멤버)를 그 참조가 읽는 리터럴이나 주어진 값으로 바꾼다. prop 하나 전체이면 attribute 형태(`fill="#1F4E79"`)로 쓴다 |
| `expand` | 함수 컴포넌트 호출을 그 호출이 평가된 JSX로 바꾼다. 노드는 받은 값으로 쓰고, 호출이 넘긴 자식은 원문 그대로 쓴다. 호출 모듈에 바인딩이 없는 컴포넌트는 결과를 쓴 모듈의 가져오기를 따라 가져온다. 실행마다 다른 요소를 만드는 호출(`map` 콜백 안에서 항목을 읽는 호출, 여러 번 호출된 컴포넌트 안의 호출)은 거부하고, 실행마다 같은 요소를 만드는 호출은 `map` 콜백 안에서도 펼친다 |
| `make-component` | 형제인 선택 요소로 함수 컴포넌트를 만들어 그 요소를 감싼 최상위 문 위에 선언하고, 선택 요소를 그 호출로 바꾼다. 체크한 값은 매개변수가 된다. 모듈의 바인딩만 읽는 값은 매개변수의 기본값이 되고, 둘레 범위의 바인딩(매개변수, `map` 항목)을 읽는 값은 호출의 attribute가 된다. 체크하지 않은 값이 둘레 범위의 바인딩을 읽으면 거부한다 |
| `rename` | 바인딩의 선언과 참조, 컴포넌트의 닫는 태그. 자기 이름으로 내보낸 바인딩은 그 바인딩을 가져오는 덱 모듈의 가져오기와 쓴 곳도 바꾼다. 축약 속성(`{ fill }`)은 키를 남긴다(`{ fill: tone }`). 패키지에서 가져온 이름, 다른 바인딩을 가리거나 다른 바인딩에 가려지는 이름은 거부한다 |
| `create-variable` · `use-variable` | 덱 설정의 `variables`가 정한 모듈(「문서 변수」)에 `@variable` 주석과 `export const 이름 = 값;`을 더하고, 각 사용처의 리터럴을 그 이름으로 바꾸고, 사용처 모듈이 변수 모듈을 가져오는 가져오기에 이름을 더한다. 그런 가져오기가 없으면 마지막 가져오기 뒤에 새 줄을 쓴다. 덱 설정에 `variables`가 없으면 주어진 경로(없으면 `variables.ts`)에 모듈을 만들고 그 키를 설정 파일에 쓴다. 값은 글자나 숫자 리터럴이고, 날짜 변수의 값은 원래 날짜를 표시 형식으로 쓴 글자다. `use-variable`은 이미 있는 변수를 가리킨다 |
| `set-variable` | 변수의 리터럴과 `@variable` 주석. 글자와 숫자 변수는 새 값을 쓰고, 날짜 변수는 바꾼 날짜나 형식으로 값을 다시 쓴다 |

`create`가 참인 `SourceEdit`(범위는 `1:1`부터 `1:1`까지)은 덱에 없는 파일을 `text`로 만들고, 응답의
`changed`에 그 파일을 넣는다. 변수 모듈과 설정 파일을 처음 만드는 편집이 이 형태다. 덱이 이미 가진 파일에
`create`를 쓰거나, 덱에 없는 파일을 `create` 없이 편집하거나, 한 요청에서 만드는 파일에 `create`가 아닌 편집을
함께 보내면 `apply_edit`이 편집을 적용하지 않고 이유를 알리는 오류로 거부한다. 경로를 잘못 쓴 편집이 모듈을
만들지 못하게 하는 규칙이다. `delete`가 참인 `SourceEdit`(범위는 `1:1`부터 `1:1`까지, `text`는 빈 문자열)은 덱이 가진
파일을 덱에서 빼고 응답의 `changed`에 그 파일을 넣는다. 편집된 파일 묶음에 없는 `changed` 경로는 지운 파일이므로, 파일을 디스크에
쓰는 쪽은 그 경로의 파일을 지운다. 덱에 없는 파일을 지우거나, 같은 요청에서 지우는 파일을 다른 편집이 건드리면 거부한다.
쓰지 않게 된 키트 복사본을 빼는 편집이 이 형태다. 덱 설정의 `variables`에 와일드카드나 덱 폴더 밖을
가리키는 경로(`..`, `/`로 시작)를 쓴 설정 파일은 `value-invalid`다.

### 원문 편집 질의

편집기가 원문을 고치기 전에 화면에 표시할 정보는 `typeslides-lang`의 질의로 구한다. 편집기는 이 질의를
프로세스 안에서 호출하고, 응답 형식의 JSON 스키마는 다른 질의와 같이 `catalog/responses/`에 생성한다.

- **블록**(`blocks`): 슬라이드 아래 노드 가운데 함수 컴포넌트 호출의 한 실행(같은 호출 위치와 같은 `map`
  항목)이 만든 노드가 한 블록이다. 호출 안의 호출은 블록 안의 블록이고, 라이브러리 컴포넌트의 노드는 그
  노드 하나가 블록이다. 슬라이드를 만든 호출(슬라이드 모듈의 컴포넌트)은 블록이 아니다. 슬라이드의 배치
  보고를 주면 블록마다 그 요소의 배치 결과를 합친 사각형을 돌려준다.
- **값의 출처**(`value_source`): `literal_of`가 찾은 리터럴과 그 리터럴을 고칠 때 바뀌는 범위를 칩으로
  돌려준다. `literal_of`는 리터럴과 함께 리터럴이 놓인 호출 단계와 값이 거친 경로(`const` 바인딩, 호출의
  prop, 매개변수 기본값, `map` 항목)를 돌려준다.

| 칩 | 리터럴이 놓인 곳 |
| --- | --- |
| `set` | 요소 자신. 슬라이드 아래에서 노드가 만들어진 함수 컴포넌트 밖이다 |
| `default` | 없음. 쓰지 않은 prop으로, 컴포넌트의 기본값이나 상속 값을 쓴다 |
| `this-only` | 노드가 만들어진 함수 컴포넌트 호출의 attribute |
| `list-item` | `map`이 실행된 배열의 그 항목 |
| `shared` | 함수 컴포넌트 정의 안(리터럴, 매개변수 기본값), 여러 곳이 읽는 `const` 바인딩, 또는 `map` 콜백 안에 쓴 요소나 호출에 항목을 거치지 않고 온 값(반복 틀). `uses`는 그 컴포넌트가 덱에서 실행된 수(호출 위치와 `map` 항목이 다른 실행을 따로 센다)이거나 바인딩을 읽는 참조의 수, 또는 반복 틀로 그린 요소의 수(같은 원문 위치와 같은 호출 위치에서 만든 노드)다. 반복 틀로 그린 요소가 하나면 그 요소 자신의 칩(`set`, `this-only`)이다 |
| `automatic` | 없음. 계산한 값이다 |

응답은 칩과 함께 리터럴의 원문 위치(줄과 열)와 바이트 범위(`literal_of`가 찾은 범위로, 따옴표와 백틱을 포함한다)를
담는다. 값 없이 이름만 쓴 prop(`<Box group>`)은 그 요소가 `true`로 쓴 값이므로 칩은 리터럴과 같은 규칙으로 정하고,
리터럴이 없으므로 원문 위치와 바이트 범위는 담지 않는다.

칩 하나를 구할 때는 고른 값에 필요한 부분만 읽는다. 편집기나 세션이 `SourceIndex`를 쥐고 빌드마다 평가한 트리와
바뀐 파일로 갱신하며(`SourceIndex::update`), 질의는 그 색인을 읽는다(`SourceIndex::value_source`). 색인은
처음 필요한 질의에서 채우는 네 부분으로 이루어진다.

- 모듈마다 가져오기에 적은 경로와, 경로마다 그 경로를 적은 모듈. 바뀐 모듈은 자기 원문만 다시 읽는다. 경로가
  어느 모듈을 가리키는지는 덱에 있는 모듈에 따라 달라지므로 질의할 때 구하고, 모듈이 생기거나 없어져도 그
  모듈만 다시 읽는다. 한 모듈을 가져오는 모듈(`SourceIndex::importers`)과 한 모듈이 가져오는 모듈
  (`SourceIndex::imports`)도 여기서 구한다. 원문만 읽으므로 덱을 평가한 엔진이 남아 있는지와 관계없이 구할 수
  있고, 빌드가 덱 컴포넌트를 연결하며 더하는 가져오기는 원문에 없으므로 포함하지 않는다.
- 내보낸 바인딩마다 그 바인딩을 읽는 모듈별 참조 수. 바뀐 모듈은 그 모듈과 바인딩의 모듈만 읽어 자기 참조
  수를 다시 센다. 다른 모듈이 읽을 수 없는 바인딩은 질의마다 그 모듈에서 센다.
- 루트의 자식과 손주마다 자른 트리 조각. 조각은 자기 노드(`Shared`)와 요소 경로, 그 노드가 거친 함수
  컴포넌트 실행을 담는다. 갱신은 노드가 그대로이고 호출의 해석에 쓴 파일이 바뀌지 않은 조각을 그대로 쓰고
  나머지만 다시 만들며, 함수 컴포넌트의 실행 수는 조각에 걸쳐 센다. 요소는 경로가 시작하는 조각에서 찾는다.
- `map` 콜백에서 만든 노드마다 같은 원문 위치와 같은 호출 위치에서 만든 노드의 수. 조각마다 세고 조각에 걸쳐
  합하며, 갱신은 다시 만든 조각의 수만 바꾼다.

호출이 부르는 함수는 모듈마다 한 번 파싱해 얻은 사실(JSX 요소의 태그가 가리키는 것, 내보낸 이름이 가리키는
함수)로 해석하고, 그 모듈의 원문이 바뀔 때까지 다시 파싱하지 않는다. 모듈 사이의 단계(가져오기의 대상, 덱
디자인의 기록)는 해석할 때마다 다시 계산하므로, 채우기와 갱신은 읽는 모듈을 한 번씩만 파싱한다.

갱신은 조각마다 포인터 하나를 비교하므로 덱 크기에 비례하는 일은 슬라이드 목록처럼 그 비교뿐이다.
`value_source`와 `value_source_in`은 질의 하나에 쓰고 버리는 색인으로 같은 답을 낸다. `Agenda`, `Footnotes`,
`SourceList`의 항목은 덱 구조를 트리 전체에서 모아 답한다.

- **목록의 출처**(`list_source`): 요소를 만든 `map`이 읽은 배열과 그 배열을 고칠 때 바뀌는 범위를 칩으로
  돌려준다. 요소 자신을 감싼 `map`과, 요소가 거친 함수 컴포넌트 호출마다 그 호출을 감싼 `map`을 따로 구한다.
  칩은 위 표를 배열에 적용한 것이다. 같은 배열을 여러 `map`이 읽거나 바깥 `map`의 항목마다 다시 읽으면 읽은
  수를 `shared`의 `uses`로 세고, 원소의 수만 읽는 참조(`items.length`)는 세지 않는다. 응답은 배열이 적힌 파일,
  배열과 각 원소의 바이트 범위, 이 요소를 만든 원소의 번호를 담는다. 식으로 계산한 목록, 데이터 파일의 행,
  라이브러리 디자인의 목록은 고칠 배열이 덱에 없으므로 답이 없다. 색인을 쓰는 방법은 값의 출처와 같고, 세션이
  프로세스 안에서만 부르므로(`Session::list_source`) 응답 스키마는 없다.
- **덱 컴포넌트의 props**(`component_props`): 함수 컴포넌트 첫 매개변수의 TypeScript 타입 주석을 oxc로
  읽어 prop마다 종류를 돌려준다. 종류는 문자열, 숫자, 불리언, 문자열 리터럴의 합집합(선택지), 배열, 객체,
  `@typeslides/components`가 내보낸 타입(`Length`, `S.Color`), 읽을 수 없음이다. 같은 모듈의 인터페이스와
  타입 별칭을 따라가고, `undefined`와 `null`은 선택 prop으로만 읽는다. 구조 분해 패턴이 준 기본값은 그대로
  돌려주고, 주석이 없는 키는 읽을 수 없음이다.

**막은 범위**: `expect.slide`와 `expect.keys`는 편집이 바꿀 수 있는 모델 경로를 정한다. `slide`만 주면
`slide:<키>` 아래, `keys`를 주면 그 키의 도형 아래(`slide`도 주면 그 슬라이드에서)만 바뀔 수 있고,
`same_deck(직전, 편집, Tier::Field(경로))`가 그 밖의 차이를 찾으면 거부한다. 슬라이드가 파트 관계로 가리키는
차트와 SmartArt의 파트는 그 슬라이드 경로 아래에 있고, 슬라이드 순서를 바꾸는 편집은 `slides`의 차이로
거부된다([import-restructuring.md](import-restructuring.md) 「`same_deck`」). 이 검사는 빌드한 두 덱을
비교하므로 편집 전 덱이 빌드되지 않으면 오류 응답을 돌려준다. 편집한 덱이 빌드되지 않으면 그 오류 진단으로
거부한다.

**내용을 고정한 편집**: `expect.content`는 원래 PPTX의 경로다. 질의는 디스크 경로를 받지 않으므로 경로는
CLI와 MCP가 읽고, `apply_edit`은 그 PPTX의 내용 요약을 받는다. 요약은 `ContentCache`가 PPTX를 한 번 가져와
빌드해 만들고 PPTX의 SHA-256으로 캐시한다. 슬라이드 키는 `typeslides import`가 정한 키다. `apply_edit`은 편집한 덱의
요약과 비교해(`Tier::Content`) 다르면 거부한다([import-restructuring.md](import-restructuring.md)
「같음의 등급」). 다시 꾸미기는 이 검사 아래에서 슬라이드의 배치와 서식만 바꾼다.

**안전 수정안의 적용**: `validate`(`typeslides check`)는 코드가 선언한 적용 가능성을 그대로 보고한다.
`typeslides check --fix`(`apply_fix`)는 덱의 모든 안전 수정안을, `apply_edit`은 편집이 새로 연 진단의 안전
수정안을 하나씩 판정한다(「수정안의 등급」). 판정은 수정안 하나만 적용한 사본을 다시 빌드해 직전 빌드와
`Tier::Field`로 비교하고 새 진단이 없는지 보는 일이다. 통과한 수정안은 모두 함께 적용하고, 범위가 겹치면
앞의 것을 남긴다. 함께 적용한 덱에 새 진단이 생기면 하나도 적용하지 않는다. 통과하지 못한 수정안은 결과에
`MaybeIncorrect`로, 선언한 경로 밖의 차이와 새 진단을 함께 적는다. 수정안 하나마다 빌드를 한 번 더 한다.

**응답**: `apply_edit`의 응답은 받아들였는지, 바뀐 파일, 거부한 진단(`refused_by`), 막은 범위 밖의
차이(`unexpected`), 판정한 안전 수정안(`fixes`), 받아들였을 때의 차이 보고(`diff`), 편집한 덱의 검사다.

## 구조화 출력

JSON 스키마로 출력을 제한할 수 있는 에이전트에게는 슬라이드 패턴마다, 또는 작성 계층 슬라이드마다 JSON
스키마를 생성한다. 작성 계층 슬라이드의 스키마와 슬라이드 패턴의 스키마는 모두 registry가 생성하고, 슬라이드 패턴의 스키마는
패턴 계약의 역할에서 만든다(`catalog/<패턴>.schema.json`). 패턴을 따른 출력은 패턴 호출의 props이고, 역할의 최대 개수가
스키마의 `maxItems`가 된다. 에이전트는 노드 트리를 돌려주고, `typeslides_author::print_deck`이
그 트리를 TSX로 출력한다. 출력기는 라이브러리 컴포넌트, `Box`, 상수 참조도 출력한다. 이 출력은 가져오기의
재작성 결과와 같은 출력기 확장이다([import-restructuring.md](import-restructuring.md) 「실행 위치」).

구조화 출력(structured output)에서는 부모별 자식 규칙이 허용 자식 스키마의 `anyOf`가 되고, 모르는
컴포넌트와 prop과 문법 오류를 만들 수 없고, 열거값이 정확하다. 스키마 제약에 맞추는 규칙은 다음과 같다.

- 재귀 스키마를 쓸 수 없으므로 스키마를 작성 계층의 실제 깊이로 펼친다: `Slide` → `Box`(정책상 2단계
  중첩까지) → 도형 → `P` → `R`. 그보다 깊은 트리는 TSX로 쓰고 `apply_edit`이 검증한다.
- 문자열 패턴을 쓸 수 없으므로 단위가 있는 값은 `{ value: number, unit: <열거> }` 객체이고, 출력기가
  `"2.5cm"`로 쓴다. 맨 숫자는 만들 수 없다.
- 숫자 범위 제약을 쓸 수 없으므로 범위는 registry 검사로 남긴다.
- `additionalProperties`는 `false`다. 슬라이드마다 스키마 하나를 써서 컴파일한 스키마의 캐시를 유지한다.
- 스키마에 넣는 props는 레코드가 선언한 props와 배치 props다. 복합 형식의 스키마 props, 그리고 재귀하거나
  복합 형식의 props를 가리키는 선언 형식은 넣지 않고, 그런 prop이 필수인 컴포넌트는 스키마에서 뺀다. 그런
  값은 TSX로 쓴다.

작성 계층 슬라이드의 스키마는 `catalog/slide.schema.json`이다. 노드는 `{ component, key, props, children }`
객체이고 텍스트 자식은 문자열이다. `typeslides_lang::print_structured_slide`가 노드 트리를 `slides/<키>.tsx`
모듈로 출력하고, 이 모듈은 가져온 덱의 슬라이드 모듈처럼 슬라이드 요소를 기본으로 내보낸다. 패턴의 스키마를
따른 내용은 `typeslides_lang::print_pattern_slide`가 같은 출력기로 그 패턴 호출 하나를 둔 슬라이드 모듈로
출력한다. 슬라이드 레이아웃은 내용의 `design`이 가리키는 디자인의 `layout_type` 토큰이고, 예제와 패턴이 쓰는 마스터에서는 이
토큰이 슬라이드 레이아웃 아이디다.

### 구조화 출력의 한도

구조화 출력을 제공하는 쪽은 스키마의 크기와 복잡도를 제한한다. 생성하는 스키마는 다음 한도를 모두 지킨다.

| 제공자 | 한도 | 출처 |
| --- | --- | --- |
| Anthropic | 한 요청의 엄격 스키마를 모두 합쳐 선택 매개변수(`required`에 없는 속성) 24개, `anyOf`나 형식 목록을 쓰는 매개변수 16개. 재귀 스키마를 쓸 수 없다 | `platform.claude.com/docs/en/build-with-claude/structured-outputs` |
| OpenAI | 객체 속성 5,000개, 중첩 10단계, 열거값 1,000개, 속성 이름과 정의 이름과 열거값과 상수값의 문자 수 합계 120,000자 | `developers.openai.com/api/docs/guides/structured-outputs` |

작성 계층 슬라이드의 스키마는 이 한도를 넘는다. 선택 매개변수가 912개, `anyOf`나 형식 목록을 쓰는 매개변수가
281개, 열거값이 1,562개이고 압축한 JSON으로 108,065자다. 이 스키마는 노드 트리를 검사하는 데 쓰고, 출력
제약에는 슬라이드 패턴의 스키마를 쓴다.

**패턴의 스키마**는 패턴 계약에서 만든다. 슬라이드 레이아웃, 채우는 개체 틀, 본문의 배치와 서식은 디자인이
정하므로 스키마에 없고, 에이전트는 패턴 호출의 내용만 쓴다.

- 속성은 계약의 역할과 설정, 그리고 디자인 목록에서 고르는 `design`이다. 필수 역할과 필수 설정이 `required`다.
- 역할의 수용량이 스키마의 제약이다. 반복 역할의 최소 · 최대 개수가 `minItems` · `maxItems`, 글 역할과 글 항목의
  글자 수 상한이 `maxLength`다.
- 자식으로 받는 역할은 `children`이다. `component` 역할은 받는 컴포넌트 가운데 하나를 `{ component, props }`로
  쓰고, 그 props는 받는 컴포넌트 계약의 역할만 둔다. 받은 컴포넌트의 설정은 TSX로 쓴다.
- 공용 정의(길이, 색, 위치)는 참조하지 않고 그 자리에 풀어 쓴다. 출력을 제한하는 스키마에는 참조를 쓸 수
  없기 때문이다.

패턴의 스키마는 `@typeslides/library`의 `catalog/<패턴>.schema.json`이고, 패턴 레코드의 `schema`와
`search_patterns` 응답의 `schema`가 그 경로를 돌려준다. `typeslides-lang`의 시험이 모든 패턴의 스키마를 위 제공자
한도로 검사하고, 패턴마다 예제 호출의 내용이 그 스키마에 맞는지, 그 내용을 출력한 슬라이드가 진단 오류 없이
빌드되는지 검사한다.

## 질의 경로

언어 서버, CLI, MCP는 같은 질의를 같은 응답 형식으로 돌려준다. 질의는 `typeslides-lang`에 한 번
구현한다.

| 질의 | CLI | MCP 도구 | 언어 서버 |
| --- | --- | --- | --- |
| 찾는 말로 컴포넌트 찾기 | `typeslides catalog search` | `search_components` | 완성과 `typeslides/catalog` |
| 컴포넌트 상세 | `typeslides catalog show` | `get_component` | 설명과 `typeslides/catalog` |
| 슬라이드 패턴 찾기 | `typeslides catalog patterns [--deck <덱>]` | `search_patterns` | `typeslides/catalog` |
| 덱 맥락 | `typeslides describe --json` | `describe_deck` | `typeslides/describeDeck` |
| 허용 자식 | `typeslides children --json` | `allowed_children` | 완성과 `typeslides/allowedChildren` |
| 검증 | `typeslides check --json` | `validate` | 진단 |
| 수정안 적용 | `typeslides check --fix` | `apply_fix` | 수정안 |
| 배치 보고 | `typeslides layout --json`(`--slide <키>`로 슬라이드를 고른다) | `layout_report` | 인레이 힌트와 `typeslides/layoutReport` |
| 이어지는 질의 | `typeslides watch <덱>` | | |
| 위치 지정자로 요소 찾기 | `typeslides layout --at <위치 지정자>`, `typeslides describe --at <위치 지정자>` | | |
| 렌더 | `typeslides render`(`--slide <키>`로 슬라이드를 고른다) | `render` | `typeslides/render` |
| 카탈로그 파일 | `typeslides catalog file` | | |
| 새 덱 | `typeslides new` | | |
| 편집 | `typeslides edit` | `apply_edit` | 수정안의 적용(클라이언트가 쓴다) |
| 덱별 선언 생성 | `typeslides types` | | `deck-types-stale`의 수정안(클라이언트가 실행) |
| 데이터 원본, 문서 변형, 일괄 생성, 원고 쪽 나눔, 공용 컴포넌트 버전, 빌드 비교, 패턴 적용, 정리 항목 | `typeslides data`, `typeslides variants`, `typeslides batch`, `typeslides paginate`, `typeslides upgrade-components`, `typeslides diff`, `typeslides suggest` | `data_sources`, `data_value`, `data_read`, `deck_diff`, `pattern_candidates`, `pattern_fill`, `restructure_suggestions` | 없음([deck-inputs.md](deck-inputs.md) 「질의 경로」) |

질의의 응답 형식은 `typeslides-lang`의 serde 형식이고, 그 JSON 스키마는 `@typeslides/components`의
`catalog/responses/<질의>.schema.json`에 생성한다. CLI는 `--json`이면 응답을 표준 출력에 JSON으로 쓰고 나머지는
표준 오류에 쓴다. 응답이 없는 질의(빌드되지 않은 덱, 모르는 컴포넌트, 적용할 수 없는 편집)는 오류 응답을 쓰고
종료 코드 1로 끝난다. `typeslides check`도 오류 진단이 있으면 1로 끝난다. `typeslides check`에 덱 폴더 대신 PPTX 파일을
주면 패키지를 읽어 패키지 검사의 진단([model.md](model.md) 「가져온 패키지」)을 같은 검사 보고로 돌려준다.
배치하지 않으므로 보고의 측정은 추정(`Estimate`)이다.

인자 가운데 `--help`나 `-h`가 있으면 명령은 아무 일도 하지 않고 자기 사용법(호출 형식, 옵션, 하는 일)만 표준 출력에 쓴 뒤 종료 코드
0으로 끝난다. 모르는 옵션이나 모자란 인자를 받은 명령은 사용법을 표준 오류에 쓰고 2로 끝난다.

`typeslides layout --slide <키>`(여러 번 줄 수 있다)는 고른 슬라이드의 배치 보고만 돌려준다. 덱은 전체를 평가하고
빌드하므로 슬라이드 번호, 링크, 섹션, 슬라이드에 걸친 번호 매기기는 전체 빌드와 같고, 각 슬라이드의 보고는
덱 전체 보고가 그 슬라이드에 주는 보고와 같다. 덱 설정이 유지하는 검토 결과(`review.kept`)가 없으면 고른
슬라이드의 텍스트만 측정한다. 유지하는 결과가 있으면 모든 슬라이드를 측정한다. 유지한 결과는 그 결과가 나온 요소에
표시되고, 슬라이드에 걸쳐 판정하는 코드(`contrast-low`, `style-divergent`, `slide-title-duplicate`)는 모든 슬라이드를
읽어야 정해지기 때문이다. 보고의 `selected`는 고른 키를 덱 순서로 담고, `composition`은 고른 슬라이드의 합이며,
`runs`는 모든 슬라이드를 읽어야 정해지므로 비운다. 덱에 없는 키는 `unknown-slide` 오류다.

`typeslides watch <덱>`은 한 프로세스가 표준 입력의 한 줄마다 질의 하나(`layout [--slide <키>]...`, `describe`,
`check`)를 받아 표준 출력에 한 줄의 JSON으로 답한다. 답은 그 명령이 `--json`으로 쓰는 답이나 오류이고, 질의가
아닌 줄은 `query-invalid`, 읽을 수 없는 덱 폴더는 `document-unreadable` 오류다. 질의마다 폴더를 다시 읽어 지난
질의와 내용이 다른 파일을 바뀐 파일로 정하고, 편집 모드와 같은 증분 경로(`Analyser`)로 빌드한다. 바뀐 파일이
닿는 모듈만 다시 평가하고, 바뀐 슬라이드의 텍스트만 다시 측정하며, 나머지 슬라이드의 측정과 검토는 지난 질의의
것을 쓴다. 그래서 `--slide`는 여기서 출력만 고른다.

### 요소 위치 지정자

뷰어에서 요소를 오른쪽 단추로 눌러 「요소 위치 복사」를, 슬라이드의 빈 곳을 오른쪽 단추로 눌러 「슬라이드 위치 복사」를
고르면 그 요소나 슬라이드를 가리키는 한 줄짜리 위치 지정자를 클립보드에 복사한다. 사용자는 이 줄을 에이전트에게 붙여
넣어 고칠 곳을 알려 주고, 에이전트는 `typeslides layout <덱> --at "<위치 지정자>"`로 그 요소를 바로 찾는다. 뷰어에 위치
지정자를 붙여 넣으면(⌘V) 그 슬라이드로 가서 요소를 고른다. 위치 지정자는 출처(provenance)에서 만든 식별자만 담으므로,
편집 모드도 같은 위치 지정자로 선택한 요소를 원문에 연결하고 같은 요소를 다시 찾는다.

TSX 덱은 원문으로 가리킨다. 파일은 요소(슬라이드 위치 지정자는 슬라이드)를 쓴 원문 파일이고 그 뒤에 줄 번호를 붙인다.
`#` 뒤에 슬라이드 키를, `/` 뒤에 요소 키를 쓴다. 키 없이 쓴 요소는 도형 트리의 자리를 1부터 센 번호로 쓰고, 그룹 안의
요소는 점으로 잇는다.

```text
slides/summary.tsx:7#summary/points  (slide 7, element 2, @85525e49a235)
slides/summary.tsx:6#summary/1  (slide 7, element 1, @85525e49a235)
slides/summary.tsx:5#summary  (slide 7, @85525e49a235)
```

PPTX는 PowerPoint가 파일을 다시 저장하거나 슬라이드 순서를 바꿔도 유지하는 값으로 가리킨다. `#` 뒤에 슬라이드 목록의
식별자(`p:sldId@id`)를 `sld` 뒤에, `/` 뒤에 도형 번호(`p:cNvPr@id`)를 `sp` 뒤에 쓰고, 도형 이름을 큰따옴표로 붙인다.
PPTX를 보는 세션은 패키지를 문자 그대로 가져와 빌드하고, 가져오기가 슬라이드 키마다 슬라이드 목록의 식별자를
기록한다(`Imported::slide_ids`). 가져오기가 만든 키와 원문은 사용자 쪽에 없으므로 쓰지 않는다.

```text
quarterly.pptx#sld262/sp1221355161 "Title 1"  (slide 7, @85525e49a235)
quarterly.pptx#sld262  (slide 7, @85525e49a235)
```

괄호 안에는 슬라이드 번호, TSX 요소의 자리(`element`), 슬라이드 내용 해시의 앞 12자리(`@`)를 쓴다. 내용 해시는
슬라이드 파트(`p:sld`)를 모델이 쓴 XML의 SHA-256이다. 슬라이드 자신의 파트만 읽으므로 덱 안의 순서, 슬라이드 키, 관계,
다른 슬라이드는 해시에 들어가지 않는다. 슬라이드 순서를 바꾸거나 다른 슬라이드를 고쳐도 해시는 그대로다. 레이아웃이
텍스트를 측정해 정한 위치도 파트에 들어가므로, 앱 글꼴이 다른 환경에서 계산한 해시는 내용이 같아도 다를 수 있다. 이때는
키로 찾고 내용이 바뀌었다고 경고할 뿐이다. 구조 지문(「구조 지문」)은 같은 구조의 슬라이드가 같은 값이 되므로 쓰지 않는다.

읽기는 줄 안에서 `#`가 든 첫 단어부터 시작해 뒤따르는 이름과 괄호까지 읽으므로, 문장 가운데 붙여 넣은 위치 지정자도
읽는다. `resolve`는 슬라이드와 요소를 다음 순서로 찾고, 무엇으로 찾았는지 돌려준다.

1. 슬라이드: 키(PPTX는 슬라이드 목록 식별자)와 해시가 모두 맞는 슬라이드, 해시가 맞는 슬라이드가 하나뿐이면 그 슬라이드,
   키가 맞는 슬라이드, 번호 순이다. 해시를 적은 위치 지정자가 키나 번호로 찾은 슬라이드는 내용이 바뀐 것이므로 `typeslides`가
   경고한다.
2. 요소: 그 슬라이드에서 키(PPTX는 도형 번호), 이름, 자리 순으로 하나만 맞는 요소를 찾는다. 원문에서 요소를 옮기거나
   둘레에 요소를 더해도 키로 찾는다.

아무 슬라이드도 맞지 않거나 슬라이드에서 맞는 요소가 없으면 `locator` 오류로 종료 코드 1을 돌려준다. 답(`located`)은
찾은 슬라이드 번호와 키, 각각을 찾은 필드(`slide_by`, `element_by`), 내용이 같은지(`same_content`), 요소의 도형 트리
위치와 텍스트, 지금 덱 기준의 새 위치 지정자(`found`)를 담는다. `typeslides layout --at`은 요소의 배치 보고 항목을, `typeslides describe
--at`은 슬라이드의 맥락을 더한다. `typeslides layout`과 `typeslides describe`는 덱 폴더 대신 PPTX 파일도 받고, 뷰어처럼 패키지를 문자
그대로 가져와 빌드하므로 뷰어가 복사한 해시와 같은 해시를 계산한다. `typeslides watch`에서는 `layout --at <위치 지정자>`,
`describe --at <위치 지정자>`로 묻고, `--at`은 줄의 나머지를 위치 지정자로 읽는다.

위치 지정자는 복사하거나 붙여 넣을 때만 만들고 읽는다. 슬라이드 하나의 요소를 한 번 읽고 그 파트를 한 번 쓰는 일이라
덱 크기와 상관없고, 편집 하나를 처리하는 증분 경로에는 일을 더하지 않는다.

CLI와 언어 서버는 `typeslides-builder`에 두고, MCP 서버(`typeslides-mcp`)는 `typeslides-editor`에서 같은
`typeslides-lang` 질의를 쓴다.

### 언어 서버가 없을 때

언어 서버는 작성 지원 질의를 전달하는 경로 가운데 하나다. 판단과 검사는 `typeslides-lang`과 registry
빌드가 하므로, 언어 서버를 쓸 수 없는 환경에서도 같은 질의를 다른 경로로 받고 실수는 빌드에서 같은
진단 코드로 거부된다. 언어 서버가 없으면 캐럿 위치의 완성 목록, 인레이 힌트, 정의로 이동만 쓸 수 없다.

| 환경 | 질의 경로 | 검사 |
| --- | --- | --- |
| 도구를 호출하는 에이전트 | MCP 도구와 CLI(위 표) | `validate`와 `apply_edit`이 모든 진단을 돌려준다. 타입 검사가 없으므로 `type_expressible` 진단도 보낸다 |
| 웹 편집기 | 편집기가 wasm으로 빌드한 `typeslides-lang`을 같은 프로세스에서 호출한다 | 편집기 화면의 진단으로 보인다 |
| 언어 서버를 연결하지 않은 편집기 | tsserver가 `index.d.ts`와 덱별 선언으로 prop 이름, 열거값, 단위 문자열, 테마 색, 프리셋 도형, 슬라이드 레이아웃 아이디를 검사한다 | 부모별 자식, 개체 틀 `idx`, 도형 키, 배치는 `typeslides check`와 빌드의 진단으로 받는다 |
| CI | 커밋한 덱별 선언으로 `tsc`를 실행한다 | `typeslides check --json`이 모든 진단을 돌려주고, 오류가 있으면 실패한다 |
| 빌드와 내보내기만 쓰는 경우 | 질의를 쓰지 않는다 | registry 빌드가 같은 진단으로 거부한다 |

**글꼴이 없는 환경**: 앱 글꼴을 찾지 못하면 배치는 추정으로 측정하고, 빌드는 `layout-estimated`를 한 번
보고하며 모든 `layout-` 진단의 측정 근거를 `Estimate`로 적는다. 에이전트와 편집기는 이 진단을 실제
줄바꿈의 결과로 다루지 않고, `apply_edit`은 추정 측정의 넘침으로 편집을 거부하지 않는다. 앱 글꼴
위치를 지정했는데 그 위치에서 읽히는 글꼴이 하나도 없으면 추정으로 측정하지 않고 실패한다. `typeslides`는
글꼴을 쓰는 명령(`export` · `import` · `render` · `check` · `describe` · `layout` · `edit` · `lsp`)을
시작할 때 앱 글꼴 위치를 확인해, 덱을 빌드하기 전에 종료하고 아무것도 쓰지 않는다. 배치 단계도 같은
확인으로 빌드를 거부한다. 실패 메시지(`the app font set reads no face`)에 처음 읽지 못한 파일의 경로가
들어 있다.

### CLI로만 쓸 때

에이전트는 언어 서버와 편집기 없이 `typeslides`와 덱 폴더만으로 덱을 쓴다. 카드와 패턴이 가리키는 패키지 파일
(`catalog/examples/<컴포넌트>.tsx`, `@typeslides/library`의 `catalog/<패턴>.schema.json`, 그 밖의 스키마)은
`typeslides catalog file <경로>`가 돌려주므로 `@typeslides/components`와 `@typeslides/library` 패키지가 디스크에 없어도
된다. 이 파일은 `typeslides-lang`의
`catalog-files` 기능으로 `typeslides`에 들어가고, 웹 편집기의 WebAssembly 빌드에는 들어가지 않는다. 명령은 다음
순서로 쓴다.

| 순서 | 할 일 | 명령 | 받는 것 |
| --- | --- | --- | --- |
| 1 | 작성 안내 읽기 | `typeslides catalog file catalog/guide.md` | 규칙, 색인, 작성 계층 타입 |
| 2 | 덱 시작 | 빈 폴더: `typeslides new <덱>`. 기존 덱: `typeslides describe <덱> --json`. PPTX: `typeslides import <파일> <덱>` | `typeslides new`는 예제와 패턴이 쓰는 마스터와 표지 슬라이드를 쓴다. 덱의 기본 텍스트 스타일(`defaultTextStyle`)과 마스터의 텍스트 스타일(`txStyles`)도 쓴다. 스타일이 없으면 PowerPoint가 자기 기본 스타일을 적용해 라틴 단어를 글자 단위로 나누기 때문이다. 슬라이드 레이아웃 아이디가 레이아웃 종류 이름이므로 패턴의 예제 모듈을 고치지 않고 슬라이드로 쓸 수 있다 |
| 3 | 계획 파일 쓰기 | `typeslides catalog file catalog/plan.schema.json`, `.typeslides/plan.json`을 쓰고 `typeslides check <덱>` | 스키마, `plan-*` 진단 |
| 4 | 패턴과 컴포넌트 찾기 | `typeslides catalog patterns <찾는 말> --json`, `typeslides catalog search <찾는 말> --json`, `typeslides catalog show <컴포넌트> --json`, `typeslides children <컴포넌트> --json` | 패턴 기록, 색인, 상세 카드, 허용 자식 |
| 5 | 패턴과 예제 원문 읽기 | `typeslides catalog file <패턴의 example>`, `typeslides catalog file <패턴의 schema>`, `typeslides catalog file <카드의 examples>` | 슬라이드 모듈의 TSX, 패턴 호출의 스키마 |
| 6 | 쓰기 | `typeslides catalog file catalog/responses/edit-request.schema.json`, `typeslides edit <덱> --edits <파일> --json` | 편집 요청 스키마, 받아들였는지, 차이 보고, 진단과 수정안. 새 슬라이드 모듈은 `1:1`부터 `1:1`까지를 바꾸는 원문 편집으로 만든다 |
| 7 | 검사와 안전 수정안 | `typeslides check <덱> --json`, `typeslides check <덱> --fix` | 진단 레코드, 시각 검토 진단, 적용한 수정안 |
| 8 | 배치 읽기 | `typeslides layout <덱> --json`, 슬라이드 하나는 `--slide <키>`, 고치며 되풀이할 때는 `typeslides watch <덱>` | 상자, 줄, 넘침, 구조 지문, 렌더 사유 |
| 9 | 렌더 | `typeslides render <덱> --out <폴더> --format png --slide <키>`, 노트는 `--notes page` 또는 `--notes text` | 렌더 사유가 있는 슬라이드의 그림. 파일 번호는 덱에서 슬라이드의 순서다 |
| 10 | 덱별 선언 | `typeslides types <덱>` | `.typeslides/deck.d.ts` |
| 11 | 내보내기 | `typeslides export <덱> <파일.pptx>` | PPTX |

가져온 덱은 `typeslides edit`의 `expect.content`에 원래 PPTX 경로를 주어 내용을 고정한 채 고친다. `--json`의 답은
`catalog/responses/<답>.schema.json`의 형식이다. 받는 쪽이 표준 출력을 끝까지 읽지 않고 닫으면(`| head`)
`typeslides`는 SIGPIPE로 끝난 프로세스와 같은 종료 상태 141로 끝난다.

## 검증

### 기계 검사

| 검사 | 형식 | 제외 대상 |
| --- | --- | --- |
| 실수 모음 | 진단 코드마다 깨진 형식과 고친 형식의 고정 자료. 깨진 형식에서는 진단이 나오고 고친 형식에서는 나오지 않는다 | |
| 재생 | 평가 실행의 에이전트 기록을 편집 순서로 저장하고, CI가 `apply_edit`으로 재생해 받아들임과 거부의 순서가 같고 마지막 진단 수가 0인지 확인한다. 알려진 실수를 통과시키는 registry 변경은 모델을 호출하지 않고도 실패한다 | |
| 안내와 코드 | 안내의 줄을 규칙 줄, 색인, 작성 계층 타입으로 나누고, 규칙 줄마다 코드가 있고, 어느 쪽에도 속하지 않는 줄이 없고, 코드마다 실수 모음 자료가 있고, 색인과 안내가 크기 상한 안이다 | |
| 관계 도식 성질 | 관계 도식 컴포넌트마다 항목 수, 텍스트 길이, 크기 props를 시드를 고정해 생성하고, 배치한 모델에서 그 컴포넌트가 보장하는 등록 규칙([components.md](components.md) 「관계 도식 컴포넌트」)을 확인한다 | |
| 계획 파일 | 계획 파일의 깨진 형식과 고친 형식, 계획과 덱이 어긋난 덱과 맞는 덱의 고정 자료로 `plan-*` 진단을 확인한다 | |
| 패턴 빌드 | 모든 패턴과 카드 예제가 작성 프로파일에서 진단 없이 빌드되고 `tsc`로 타입 검사를 통과한다 | |
| 수정안 판정 | 실수 모음의 안전 수정안을 모두 적용하고 `Tier::Field` 비교를 통과한다 | |
| 메타데이터 완전성 | 작성 계층의 모든 레코드에 한 줄 설명, 쓰는 상황, 예제가 하나 이상 있다. `related`, `Instead`, `expands_to`, `Accept::Component`의 이름이 모두 컴포넌트 이름이다. `RESERVED_NAMES`의 모든 항목에 레코드가 있다 | 쓰는 상황이 없는 기본 컴포넌트 |
| 라이브러리 전개와 레코드 | 라이브러리 레코드마다 예제 props로 `expand`한 결과가 `expands_to` 컴포넌트다. 레코드가 선언하지 않은 prop을 읽는 전개는 실패한다 | |
| 자식 규칙과 빌드 | 구조 컴포넌트와 작성 계층 부모마다 모든 컴포넌트 이름으로 `<부모><자식/></부모>`를 필수 props를 채워 쓰고, 빌드가 받는지와 `children_of`를 비교한다 | 스키마 부모(같은 `targets_for`를 쓴다. 시드를 고정해 실행마다 무작위로 고른 1,000쌍을 검사) |
| 자식 형태와 스키마 대응 | 생성한 컴포넌트마다 `children` 타입이 `child_target`의 받는 컴포넌트와 텍스트 슬롯 유무와 맞는다 | |
| 단위 차분 | 문자열 모음(`"1e2cm"`, `" 1cm"`, `"1 cm"`, `".5cm"`, `"-0cm"`, `"1.cm"`, `"1_000cm"` 등)을 `tsc`가 `Length`로, 단위 파서가 판정하고, 판정이 다르면 고치거나 시험에 결정으로 적는다 | |
| 예제 빌드 | 모든 `catalog/examples/*.tsx`와 슬라이드 패턴이 `typeslides_doc::export_pptx`로 내보내지고 `tsc`를 통과한다 | |
| 언어 서버 프로토콜 | 캐럿 표시(`/*|*/`)가 있는 `testing/lsp/<사례>/`의 완성, 설명, 정의, 진단, 수정안, 인레이 힌트 응답을 `expected.json`에 기록하고 비교한다(`TYPECORE_LSP_RECORD=1`로 다시 기록). 수정안의 편집을 적용해 다시 빌드하면 그 진단이 사라진다 | |
| 증분과 전체 | 기록한 편집 세션을 재생하고, 편집마다 증분 빌드의 모델, 배치 보고, 진단이 전체 빌드와 같다. 시작 덱은 슬라이드를 섹션 하나에 두고, 세션의 첫 편집이 슬라이드를 추가한다. 첫 편집은 추가한 슬라이드만 전개하고, import 줄 때문에 위치가 달라진 나머지 전개는 위치만 새 위치로 바꿔 다시 쓴다(`subtrees_moved`). 그 뒤 `deck.tsx`를 건드리지 않는 편집은 바꾼 슬라이드 하나만 다시 전개하고 나머지 전개는 앞선 빌드의 것을 그대로 쓴다(`Work`의 `subtrees_expanded`와 `subtrees_reused`로 센다) | |
| 편집 한 번의 작업량 | 슬라이드 50장 덱과 500장 덱에서 슬라이드 한 장의 글자를 고치면, 평가에서 새로 만들고 읽는 요소, 다시 검사하는 모듈, 다시 만드는 슬라이드, 다시 전개하는 루트 손주, 레지스트리가 하나씩 들여다보는 루트 손주와 직전 빌드와 하나씩 비교하는 슬라이드, 린트 규칙이 다시 읽는 루트 손주의 수가 같다(`Work`의 `elements_made`, `elements_read`, `modules_linted`, `slides_built`, `subtrees_expanded`, `subtrees_visited`, `slides_compared`, `subtrees_walked`, `subtrees_linted`). 슬라이드를 섹션에 둔 덱도 같다 | |
| 위치 | 한글, 이모지, 탭이 있는 덱에서 모든 진단의 범위가 그 요소를 덮는다(UTF-16) | |
| 메모리 | 빌드가 따르는 편집 K번 뒤 보유 할당 수가 일정하다 | |

PowerPoint로 여는 검사는 PowerPoint가 있는 컴퓨터에서 VRT 절차([architecture.md](architecture.md) 「검증」)로 실행하고 이 CI 묶음에 넣지 않는다.

### 작성 평가

작성 평가는 이 설계가 막으려는 것을 직접 센다. 점수는 **출력에 이른 실수 수**이고, 모든 과제에서
목표는 0이다.

**과제**: 표지, 목차, 섹션 구분, 글머리 목록(짧은 것, 긴 것, 두 단계), 두 열 비교, 수치 타일(3개와
4개), 타임라인(5단계와 8단계), 절차, 표(5×4, 병합 포함), 해설이 있는 막대 · 꺾은선 · 원형 차트, 설명이
붙은 그림, 인용, 마무리. 언어는 영어, 한국어, 일본어, 중국어 간체와 번체, 라틴 문자와 한글 혼용이다.
덱은 기본 마스터의 새 덱, `testing/decks/quarterly`, 가져온 덱, 16:9가 아닌 크기의 덱이다. 개요에는 일부러
긴 텍스트를 넣어 맞추기를 과제에 포함하고, 결과를 비교할 수 있도록 과제마다 문자열과 숫자를 고정한다.

**지표**(모두 기계가 계산한다)

| 지표 | 정의 |
| --- | --- |
| 출력에 이른 실수 | 마지막으로 받아들인 덱의 오류 심각도 진단 수, 정책을 넘은 배치 위반(넘침, 슬라이드 밖, 텍스트끼리 겹침), 조립 오류, 모델 왕복 실패(내보내기, 가져오기, 다시 평가, 비교)의 합 |
| 첫 쓰기 수락률 | 거부 없이 받아들인 `apply_edit` 호출의 비율 |
| 수리 횟수 | 슬라이드마다 받아들여지기까지 거부된 쓰기 수 |
| 코드별 진단 | 어떤 안내 줄이나 타입이 빠졌는지 찾는 분포 |
| 컨텍스트 토큰 | 안내, 도구 결과, 렌더의 토큰 수(API `usage`) |
| 스타일 어긋남 | 덱마다 `style-divergent` 수 |
| 라이브러리 사용 | 작성 계층 컴포넌트로 쓴 도형의 비율 |

**조건**: A는 이 설계의 안내, 도구, 언어 서버와 같은 진단이다. B는 `tsc` 오류와 `typeslides export` 오류만 주는
TSX 작성이다. 타입 정의 전체를 주는 조건은 선언 파일이 약 98만 자로 컨텍스트에 넣을 수 없어 기준
조건이 되지 못한다. C는 펼친 스키마가 덮는 슬라이드 종류의 구조화 출력이다. A+S는 A에 작성 스킬을 더한
조건이다. A와 A+S를 같은 과제와 같은 지표로 채점하고, 그 차이로 스킬이 더하는 것을 잰다. 스킬은 실행의
입력으로 커밋을 고정해 주고, 실행 기록에 그 커밋을 적는다. 점수 정의는 바꾸지 않고, 두 조건의 구조 지문
분포와 구성 수 요약을 함께 보고한다.

**실행**: 가장 큰 모델을 주 조건으로 하고, 작은 모델로 제약이 어디까지 통하는지 본다. 안내는 캐시되는
시스템 앞부분, 도구는 도구 호출로 준다. 조건마다 과제를 N번 실행하고 N은 시범 실행의 분산으로 정한다.
실행 도구, 과제 파일, 채점기는 `testing/` 아래에 두고 작성 스킬은 두지 않으며, 채점기는 `typeslides check`, 배치 보고, 왕복 검사를 그대로
쓰므로 점수는 재현할 수 있는 빌드 결과다. API를 호출하는 실행은 비용이 들므로 CI는 호출하지 않는다.

## 결정 대기

- 작성 평가 비용: API를 호출하는 실행을 누가 시작하고 실행마다 예산을 얼마로 둘지. 사용자가 실행 시점에 정한다
