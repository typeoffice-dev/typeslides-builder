# 덱 입력, 문서 변형, 빌드 비교

TSX 모듈 밖에서 빌드에 들어가는 입력(데이터 파일, 덱 용어집, 문서 변형 파일, 일괄 생성 설정, 공용 컴포넌트의 버전 고정)과,
덱 구조를 읽는 컴포넌트, 두 빌드를 비교하는 질의를 정한다. 진단 코드와 그 심각도는
[agent-authoring.md](agent-authoring.md) 「코드 목록」, 크레이트와 의존 방향은 [architecture.md](architecture.md)가 정한다.
가져온 PPTX의 재작성은 [import-restructuring.md](import-restructuring.md)를 따른다.

## 원칙

- **빌드는 덱 파일만 읽는다.** 데이터 파일, 변형 파일, 용어집은 덱 폴더 안의 파일이고, 빌드는 덱 폴더 밖의 경로를 읽지
  않는다. 같은 덱 폴더는 어느 컴퓨터에서든 같은 모델과 같은 PPTX를 낸다.
- **입력이 바뀌면 바뀐 슬라이드만 다시 빌드한다.** 새 입력은 모두 `typeslides-doc`의 `Memo`가 슬라이드를 다시 쓰는 조건에
  들어가고, 「증분과 전체」 시험이 새 입력을 바꾸는 편집에서도 증분 빌드와 전체 빌드를 비교한다.
- **값은 출처를 잃지 않는다.** 값의 출처 질의는 리터럴, 데이터 참조, 문서 변형 값, 덱 구조 가운데 무엇에서 왔는지를 돌려준다.
- **원문 밖 파일의 형식은 registry가 생성한 JSON 스키마다.** 스키마는 `@typeslides/components`의 `catalog/`에 생성하고,
  깨진 파일은 그 파일 위치의 진단이다.

## 덱 파일

| 경로 | 담는 것 | 읽는 곳 | 스키마 |
| --- | --- | --- | --- |
| `.typeslides/config.json` | 덱 정책, 린트 프로파일 경로, 문서 변수 모듈, `variants`, `library`, `kits` | 빌드, 검토 | `catalog/config.schema.json` |
| `kits/<키트>/` | 적용한 키트의 복사본: `kit.json`, `master.tsx`, 키트 디자인, 화면 문구([component-model.md](component-model.md) 「키트」) | 빌드(화면 문구는 앱) | `catalog/kit.schema.json`, `catalog/kit-design.schema.json` |
| `.typeslides/plan.json` | 계획 파일 | 계획 진단, 덱 맥락 | `catalog/plan.schema.json` |
| `.typeslides/glossary.json` | 덱 용어집 | 용어 진단, 덱 맥락 | `catalog/glossary.schema.json` |
| `.typeslides/batch.json` | 일괄 생성 설정 | `typeslides batch` | `catalog/batch.schema.json` |
| `.typeslides/paginate.json` | 원고 쪽 나눔 설정 | `typeslides paginate` | `catalog/paginate.schema.json` |
| `.typeslides/paginate/<흐름>.json` | 수렴한 쪽 나눔의 캐시: 맥락 키, 쪽마다 문단, 쪽 상자 크기, 수용 줄 수, 문단마다 줄 수 | `typeslides paginate` | 없음 |
| `.typeslides/measures.json` | 텍스트 측정의 캐시: 측정 환경 요약값, 텍스트마다 측정 결과와 글꼴 응답 | `typeslides check`, `typeslides layout`, `typeslides describe`, `typeslides watch` | 없음 |
| `.typeslides/measures/<선택 요약값>.json` | 문서 변형 선택 하나의 텍스트 측정 캐시 | `typeslides check --variant` | 없음 |
| `.typeslides/watch/socket` | 덱을 맡은 `typeslides watch --serve`의 소켓. 폴더는 소유자만 열 수 있다(0700, 소켓 0600) | `typeslides query` | 없음 |
| 데이터 파일(관례로 `data/`) | CSV, Excel 통합 문서, JSON | 평가(데이터 참조) | 없음 |
| `variants/<축>/<아이디>.json` | 문서 변형 값과 번역 | 변형을 받는 빌드 | `catalog/variant.schema.json` |

덱 폴더 읽기는 점으로 시작하는 항목 가운데 `config.json`, `plan.json`, `glossary.json`만 덱 파일에 넣는다. `batch.json`은
`typeslides batch`가, `paginate.json`과 `paginate/`는 `typeslides paginate`가, `measures.json`과 `measures/`는 측정 캐시를 쓰는 명령이 직접 읽고, `.typeslides/`의
다른 파일과 폴더는 빌드가 읽지 않는다.

측정 캐시는 `typeslides check`, `typeslides layout`(`--slide` 포함), `typeslides describe`가 실행을 마칠 때, `typeslides watch`가 입력이 끝날 때 덱 폴더 안 쓰기 규칙으로
쓰고 다음 실행에서 읽는다. `typeslides watch`는 시작할 때 읽고, 편집마다 쓰지는 않는다. 문서 변형을 고른 검사는 선택을 적은
문자열(`language=en`)의 SHA-256 앞 8바이트로 이름 지은 파일을 쓰고, 측정 환경 요약값에도 선택을 넣는다.
`typeslides render`와 `typeslides export`는 슬라이드 읽기를 하지 않으므로 이 캐시를 쓰지 않는다. `typeslides new`가 쓰는 `.gitignore`는
`measures.json`, `measures/`, `paginate/`, `watch/`를 버전 관리에서 뺀다.

`typeslides watch --serve`는 덱마다 한 프로세스로 `.typeslides/watch/socket`에서 질의를 받는다. 질의 하나에 JSON 답 한 줄을
보내고, 동시에 온 질의는 도착한 순서대로 하나씩 답한다. `stop` 질의를 받거나 `--idle`(기본 900초) 동안 질의가 없으면
측정 캐시를 쓰고 소켓을 지운 뒤 끝난다. 같은 덱에 두 번째 서버는 띄우지 않는다. 응답하지 않는 소켓은 지우고 새로 만든다.
`.typeslides`가 링크이거나 덱 밖을 가리키면 서버를 시작하지 않는다. 소켓 경로 길이 제한이 있어 프로세스는
`.typeslides`로 이동한 뒤 상대 경로로 소켓을 연다. `typeslides query`는 서버가 있으면 서버에 묻고, 없으면 그 질의 하나를 위한
watch를 만들어 답한다. 텍스트마다
측정에 쓰는 값(상속 값을 적용한 텍스트 본문, 자동 맞춤, 도형, 상자 크기, 테마의 스크립트 글꼴)의 SHA-256을 키로 삼는다.
파일 머리에는 측정 환경의 요약값을 둔다. 요약값은 `typeslides` 실행 파일(버전, 크기, 수정 시각), 앱 글꼴 파일의 SHA-256,
설치 글꼴 목록, 줄바꿈 규칙, 내장 글꼴의 내용, 덱의 글꼴 파일로 만든다. 요약값이 다르거나, 형식이 다르거나, 본문의
체크섬이 맞지 않는 파일은 읽지 않고 모든 텍스트를 다시 잰다. 일부 슬라이드만 읽는 실행은 읽지 않은 슬라이드의 텍스트를 파일에 그대로 남긴다. 모든 슬라이드를 읽은 실행 뒤에는 그 실행에서 읽은 텍스트만 남으므로 크기는 덱의
텍스트 수를 넘지 않고, 64 MiB를 넘으면 쓰지 않는다.

### 덱 폴더 밖 읽기

덱 입력(모듈, 원고, 그림, 데이터, 글꼴 파일, 설정)은 모두 덱 폴더의 실제 위치 안에서만 읽는다. 덱 폴더 읽기, 놓아 둔
파일을 다시 읽는 자산 저장소, 바뀐 파일을 다시 읽는 세션 동기화, 언어 서버의 파일 읽기가 같은 규칙을 쓰므로 `typeslides`의 모든
명령, `typeslides watch`, `typeslides paginate`, 뷰어와 편집기가 같은 결과를 낸다.

- 심볼릭 링크는 따라간 위치가 덱 폴더 안이면 따라간다. 덱 안 폴더를 가리키는 링크는 그 폴더를 한 번만 읽으므로 순환
  링크도 끝난다.
- 경로의 어느 부분이든 링크를 따라간 위치가 덱 폴더 밖이면 읽지 않고, 덱 경로와 따라간 위치를 밝힌 오류로 읽기 전체를
  멈춘다. 덱 폴더 자체가 링크이면 그 링크가 가리키는 폴더가 덱 폴더다.
- 덱 경로 하나를 읽을 때 빈 부분, `.`, `..`, `/`로 시작하는 경로, 역슬래시, 드라이브 문자는 받지 않는다. 모듈의 가져오기와
  자산 참조는 디스크가 아니라 읽어 둔 덱 파일에서 찾으므로, `..`나 `/`로 덱 밖을 가리켜도 덱 밖 파일은 찾지 못한다.

덱 폴더에 쓰는 일도 같은 경계를 지킨다. 세션이 편집을 파일에 쓰고 지울 때, `typeslides check --fix`, `typeslides edit`, `typeslides migrate`,
`typeslides types`, `typeslides import`, `typeslides new`, `typeslides paginate`가 덱 파일을 쓸 때가 모두 여기에 해당한다.

- 경로의 폴더와 파일 자체가 링크이면 따라간 위치가 덱 폴더 안일 때만 그 위치에 쓴다. 밖이면 아무것도 쓰지 않고 덱 경로를
  밝힌 오류로 멈춘다.
- 없는 폴더는 이미 확인한 폴더 아래에 하나씩 만들므로, 링크를 거쳐 폴더를 만들지 않는다.
- 파일을 지울 때 그 파일이 링크이면 링크만 지우고 가리키는 파일은 건드리지 않는다.
- `typeslides export`와 `typeslides render`의 출력 위치는 위 폴더부터 한 단계씩 실제 위치로 풀어 본다(링크를 따라가고, 파일 시스템이
  기록한 대소문자로). 어느 단계가 덱 폴더 안으로 들어가면 나머지는 그 위치부터 덱 경로로 쓰고, 끝까지 덱 폴더에 들어가지
  않으면 풀어 낸 위치에 쓴다.
- 파일은 옆에 임시 파일로 쓴 뒤 이름을 바꿔 넣으므로, 읽는 쪽이 반쯤 쓴 파일을 보지 않고 그 자리의 링크는 따라가지 않고
  바꾼다.

## 출처 키

출처 키(provenance key)는 원문 리터럴 하나를 원문 바이트 위치 없이 가리키는 글자열이다. 문서 변형 값, 번역, 두 빌드의 요소
대응이 이 키를 쓴다. 바이트 위치는 앞쪽 편집으로 바뀌므로 키로 쓰지 않는다.

```
<모듈 경로>#<구조 경로>@<값 경로>

slides/results.tsx#default/Slide[0]/Box["kpis"]/KpiTile[1]@value
slides/results.tsx#default/Slide[0]/TextBox["summary"]/P[0]@$text
components/Kpi/designs/basic.tsx#default/Box[0]/Shape[0]@fill
styles.ts#body@size
```

- **모듈 경로**: 리터럴이 놓인 모듈의 덱 상대 경로.
- **구조 경로**: 모듈 최상위 선언에서 시작한다. 첫 단계는 `export default`면 `default`, 그 밖에는 선언 이름(함수 컴포넌트
  `Kpi`, 상수 `body`)이다. 뒤 단계는 JSX 요소마다 `태그["키"]`, 키가 없으면 `태그[n]`(형제 JSX 요소 사이 순번, 0부터, 텍스트
  자식은 세지 않는다)이고 `/`로 잇는다. 이 규칙은 진단의 요소 경로와 같고, 범위만 모듈 하나다.
- **값 경로**: prop 이름과 그 아래 경로(`fill.lumMod`, `items[2].label`), 상수의 경로(`size`), 또는 번역 단위
  `$text`(문단 하나의 글자 전체).

같은 리터럴을 여러 노드가 쓰면(함수 컴포넌트 정의 안의 리터럴, 여러 곳이 읽는 상수) 키도 하나다. 그래서 그 키의 변형 값은
그 리터럴을 쓰는 모든 노드에 적용된다.

키는 모듈 경로가 바뀌거나, 경로의 키 없는 단계 앞에 형제가 끼거나 빠지거나, 태그 이름이나 값 경로가 바뀔 때만 바뀐다. `design` prop은 경로에 포함되지 않으므로 디자인을 바꿔도 키가 그대로다
([component-model.md](component-model.md) 「문서 변수, 데이터 연결, 문서 변형」).
`typecore-author`는 다음 함수를 제공한다.

| 함수 | 하는 일 |
| --- | --- |
| `provenance_key(module, index, range) -> Option<ProvenanceKey>` | 모듈 `module`의 리터럴 범위의 키. 리터럴이 아니면 없다 |
| `resolve_key(index, key) -> Option<Range>` | 키가 가리키는 지금 원문의 리터럴 범위 |
| `ensure_keys(module, source, index, key, rules) -> Option<Vec<SourceEdit>>` | 경로의 키 없는 JSX 요소에 `key`를 더하는 원문 편집. 키는 가져오기의 키 규칙([import-restructuring.md](import-restructuring.md) 「키」)으로 만든다. 키가 지금 원문의 요소를 찾지 못하면 없다 |

## 데이터 원본

### 형식

| 형식 | 확장자 | 읽기 |
| --- | --- | --- |
| CSV | `.csv`, `.tsv` | `csv` 1.4.0(2025-10-17 배포, Unlicense 또는 MIT). 인코딩은 BOM이 있으면 그 인코딩(UTF-8, UTF-16), 없으면 참조의 `encoding` 옵션이나 UTF-8이다. UTF-8이 아닌 인코딩(`euc-kr`, `shift_jis`, `gb18030`)은 `encoding_rs` 0.8.42(2026-09-24 배포, (Apache-2.0 OR MIT) AND BSD-3-Clause)로 푼다 |
| Excel 통합 문서 | `.xlsx`, `.xlsm` | `typecore-data`의 자체 읽기. 아래 「Excel 통합 문서 읽기」 |
| JSON | `.json` | `serde_json` 1.0.154(2026-10-11 배포, MIT OR Apache-2.0). 워크스페이스가 이미 쓴다 |

버전은 모두 2026-10-18에 crates.io에서 읽은 최신 안정 버전이다.

빌드는 인코딩을 추측하지 않는다. BOM도 `encoding`도 없는 CSV가 UTF-8로 읽히지 않으면 `data-encoding` 오류다. 추측은 같은
파일을 다른 인코딩으로 읽을 수 있어 결과가 결정적이지 않기 때문이다. 인코딩을 고르는 일은 파일을 연결하는 도구가 미리
보기로 하고, 고른 값을 원문의 `encoding` 옵션에 쓴다.

### Excel 통합 문서 읽기

`calamine` 0.36.1(2026-07-27 배포, MIT, 2026-10-18 확인)은 쓰지 않는다. `calamine`은 `zip` ^8.6과
`quick-xml` ^0.41을 요구해, 빌더가 쓰는 `zip` 2.2 · `quick-xml` 0.37 옆에 두 번째 버전을 더한다(두 크레이트의 최신 버전은 9.0.4와
0.42.0이라, 빌더가 최신 버전으로 옮겨도 `calamine` 때문에 버전이 둘로 남는다). 데이터 연결에 필요한 것은 OOXML 통합 문서뿐이고,
빌더는 이미 `typeslides-pptx`에서 차트의 내장 통합 문서를 쓰고(`xlsx::write`) 그 시트와 범위를 읽는다(`chart_ranges`).
그래서 `typecore-data`가 같은 `zip`과 `quick-xml`로 다음을 읽는다.

- `xl/workbook.xml`: 시트 이름과 순서, 정의된 이름(`definedName`, 통합 문서 범위와 시트 범위), 1904 날짜 체계(`date1904`).
- `xl/_rels/workbook.xml.rels`: 시트 파트 경로.
- `xl/sharedStrings.xml`: 공유 문자열. 서식 있는 런은 글자만 이어 붙인다.
- `xl/styles.xml`: 셀 서식(`cellXfs`)의 숫자 서식(`numFmtId`, `numFmts`). 날짜 서식인 셀의 수를 날짜로 읽는 데만 쓴다.
- 시트 파트의 셀: `t` 값 `s` · `str` · `inlineStr` · `n` · `b` · `e` · `d`. 수식 셀은 저장된 값(`<v>`)을 읽고 수식을 다시
  계산하지 않는다.

`.xls`, `.xlsb`, `.ods`는 읽지 않고 `data-format` 오류를 낸다(`expected`에 「.xlsx로 저장」). `typeslides-pptx`의 차트 범위
검사도 이 읽기를 쓰도록 옮긴다. 워크스페이스의 `zip`과 `quick-xml`을 최신 버전으로 옮기는 일은 의존성 감사
(`scripts/dependency-audit.py`)의 별도 항목이다.

### 참조 API

`@typeslides/components`는 `data`를 내보낸다. 덱은 데이터 파일마다 모듈 최상위 상수 하나를 두고 그 상수의 메서드로 값을
읽는다.

```tsx
import { data } from "@typeslides/components";

const sales = data("data/매출.xlsx");
const regions = data("data/지역.csv", { encoding: "euc-kr" });
const metrics = data("data/지표.json");

<KpiTile label="매출" value={sales.cell("실적!B3", { format: "#,##0억", divide: 100000000 })} />
<BarChart {...sales.table("실적!A1:D5", { header: "row" })} />
{regions.rows("A1:C5", { key: "지역" }).map((r) => (
  <RegionCard key={r.key} name={r.text("지역")} share={r.text("비중", { format: "0%" })} />
))}
<TextBox>{metrics.cell("revenue.q3", { format: "#,##0" })}</TextBox>
```

| 메서드 | 돌려주는 값 |
| --- | --- |
| `cell(ref, { format?, divide? })` | 셀 하나의 값. `format`이 있으면 서식을 적용한 글자, 없으면 수 · 글자 · 참거짓. 날짜 셀은 `format`이 없으면 `YYYY-MM-DD` 글자 |
| `table(range, { header? })` | 차트 컴포넌트의 `categories`와 `series` prop(항목 이름과 계열). 차트 요소에 전개 구문(`{...sales.table(…)}`)으로 쓴다. `header`는 `"row"`(첫 행이 계열 이름, 기본) · `"column"` · `"none"`(열마다 열 문자를 이름으로 한 계열, 행마다 시트 행 번호를 이름으로 한 항목) |
| `rows(range, { key? })` | 행마다 객체 하나인 배열. 첫 행은 머리글이다. 행 객체의 `key`는 `key` 열의 값(없으면 행 번호), `text(열, { format? })`는 글자, `value(열)`은 값 |

- 참조: `시트!B3`, `'분기 실적'!B3`, 시트 이름을 생략한 `B3`(첫 시트, CSV는 시트가 하나), 범위 `A1:D5`, 정의된 이름
  `매출_3분기`. JSON은 점과 `[n]`으로 쓴 경로(`items[2].name`)다.
- 서식 문자열은 Excel 숫자 서식의 부분 집합이다: `0`, `#`, `,`(천 단위), `.`, `%`, 따옴표나 그대로 쓴 글자(`억`, `"건"`),
  `;`로 나눈 음수 서식, 날짜 · 시각 토큰(`yyyy`, `yy`, `m`, `mm`, `d`, `dd`, `h`, `hh`, `ss`). `divide`는 서식을 적용하기 전에
  나누는 수다. 반올림은 Excel과 같이 0에서 먼 쪽이고, 수를 가장 짧은 10진 표기로 바꾼 뒤 10진 자릿수에서 반올림하므로 플랫폼마다
  같은 글자가 나온다.
- 찾을 수 없는 참조는 글자 `#REF!`(차트 값은 빈 점)로 평가하고 진단을 낸다. 오류 진단이 있으므로 내보내기는 쓰지 않는다.

### 평가와 출처

- `typeslides-doc`은 평가할 때 호스트 함수 하나를 `typeslides-script`에 등록한다. 함수는 덱 파일(`Sources`)에서 데이터 파일의
  바이트를 받아 해석하고, 해석 결과를 (경로, 내용 해시)로 캐시한다. 원문 편집은 데이터 파일을 다시 해석하지 않는다. 캐시는 그
  파일의 바이트가 바뀌거나 덱이 그 파일을 더 이상 참조하지 않으면 놓고, 자산과 같은 예산(`ASSET_BUDGET`)으로 크기를 제한한다.
- 데이터 파일은 모듈이 아닌 덱 파일이므로, 바뀌면 덱을 다시 평가하고 평가한 부분 트리가 같은 슬라이드는 `Memo`가 다시 쓴다.
  다시 평가할 때는 그 파일을 `data(…)`로 쓴 모듈과 그 모듈을 가져오는 모듈만 다시 실행하고, 다른 모듈의 인스턴스와 배치 결과는
  직전 빌드의 것을 쓴다.
- `literal_of`는 값을 만든 식을 거슬러 `data("<리터럴 경로>", <리터럴 옵션>)`로 초기화한 최상위 상수의 메서드 호출(리터럴
  인자)이면 출처 `ValueSource::Data { file, sheet, reference, format }`를 돌려준다. `rows()` 결과에 실행한 `map` 콜백 안의 값은
  런타임이 기록한 항목 인덱스로 행을 정해 셀 주소(`B3`)를 계산한다.
- 린트: `statement-subset`은 `data(…)`로 초기화한 최상위 `const`를, `expression-subset`은 그 상수의 메서드 호출(리터럴 인자)과
  `rows()` 결과의 `.map`을 받는다.
- 빌드 결과는 읽은 데이터 파일(`Built.data_files`: 경로, 형식, 상태, 시트)과 읽기 목록(`Built.data_uses`: 파일, 참조, 읽은 셀이나
  범위, 값, 읽기를 쓴 위치)을 담는다. 그 값을 쓴 요소 경로는 데이터 원본 질의가 평가한 트리에서 찾는다. 덱을 소유한
  프로세스는 이 목록의 파일을 감시하고, 덱 폴더 밖 원본의 감시는 빌더가 하지 않는다.

### 질의

| 질의 | CLI | MCP 도구 | 결과 |
| --- | --- | --- | --- |
| 데이터 원본 목록 | `typeslides data <덱> --json` | `data_sources` | 파일마다 형식, 상태(읽음 · 없음 · 읽을 수 없음), 시트, 참조와 값과 쓴 요소 |
| 값의 출처 | | `data_value` | 요소와 prop의 값과 데이터 출처(파일, 시트, 셀이나 범위, 서식) |
| 시트 읽기 | `typeslides data <덱> <파일> --sheet <이름> --range <범위> --json` | `data_read` | 셀 값의 표. 연결할 셀을 고르는 도구가 쓴다 |

## 덱 구조를 읽는 컴포넌트

### 덱 구조

평가가 끝나면 빌더는 평가한 트리에서 덱 구조(`typeslides_registry::structure::DeckStructure`)를 만들고, 구조 컴포넌트는 그
덱 구조를 읽어 전개한다. 덱 구조는 `Registry::expand_tree`가 라이브러리 컴포넌트를 전개하기 전에 만든다.

| 항목 | 내용 |
| --- | --- |
| 섹션 | 이름, `Section` 요소의 위치(이름 리터럴은 `literal_of`가 그 요소에서 찾는다), 속한 슬라이드 키 |
| 슬라이드 | 키(JSX 키, 없으면 덱 순번으로 `slide<n>`), 번호(`Presentation`의 `firstSlideNum`, 없으면 1에서 시작하고 숨긴 슬라이드를 센다), 숨김 여부(`hidden` 또는 `show={false}`), 섹션, 제목 글자, 이 슬라이드에 나온 각주 번호, `Footnotes`가 있는지, `Agenda`의 수 |
| 각주 | 덱 순서의 목록: 아이디(없으면 글자), 글자, 처음 나온 슬라이드 키, 번호 |
| 출처 목록 | 덱에 `SourceList`가 있는지 |

- 제목 글자는 슬라이드의 첫 제목 개체 틀(`Title`, `CenteredTitle`, `type`이 `title`이나 `ctrTitle`인 개체 틀)의 글자다. 문단과
  줄 바꿈은 공백 하나로, 이어진 공백은 하나로 쓰고, `Footnote`와 `SlideRef`의 글자는 넣지 않는다.
- 발표자 노트, 메모, 테마 재정의에 든 각주와 제목은 슬라이드의 각주와 제목으로 세지 않는다.

문서 변형이 뺀 슬라이드는 덱 구조에 넣지 않는다. 그래서 번호는 변형마다 다시 계산한다.

### 컴포넌트

| 컴포넌트 | props | 전개 |
| --- | --- | --- |
| `Agenda` | `highlight`(`"current"` 기본 · 섹션 이름 · `"none"`), `numbered`, `pageNumbers`, 글자 props | 섹션마다 문단 하나인 글상자. 강조한 섹션은 굵게 쓴다. `"current"`는 이 슬라이드가 속한 섹션이다. `numbered`는 문단에 `arabicPeriod` 자동 번호를, `pageNumbers`는 이름 뒤에 탭과 그 섹션 첫 슬라이드의 번호를 쓴다 |
| `Footnote` | `id`(선택), 런 props, 자식 글자 | 글자 안의 위 첨자(`baseline` 30%) 번호 런. 같은 아이디(없으면 같은 글자)는 같은 번호다 |
| `Footnotes` | 글자 props | 이 슬라이드에 나온 각주마다 문단 하나인 글상자: 위 첨자 번호와 글자 |
| `SourceList` | `title`, 글자 props | 덱의 모든 각주를 번호 순서로 쓴 글상자. `title`이 있으면 첫 문단에 굵게 쓴다 |
| `SlideRef` | `to`(슬라이드 키), `format`(`{n}`, `{title}`을 담은 글자, 기본 `"{n}"`), 런 props | 대상 슬라이드의 번호와 제목을 넣은 글자. 런에 그 슬라이드로 가는 `a:hlinkClick`(`ppaction://hlinksldjump`)을 쓴다 |

- 글자 props는 `size`와 `color`이고 모든 런에 쓴다. `Agenda`, `Footnotes`, `SourceList`는 `TextBox`처럼 `frame`, `name`과
  잔여 `shape`을 받는다.
- 각주 번호는 슬라이드 순서대로, 슬라이드 안에서는 도형 트리 순서대로 매긴다. 아이디가 같은 각주의 글자는 그 가운데 글자를 쓴 첫
  각주의 글자다.
- 섹션이 없는 덱의 `Agenda`는 빈 목록으로 전개한다. 이름으로 지정한 `highlight`가 있으면 아래 「진단」의 경고를 낸다.
- `SlideRef`의 `to`가 덱에 없는 키면 `format`과 관계없이 붉은색(`#C42B1C`) 「#참조 없음」을 쓰고 하이퍼링크를 쓰지 않는다. 이
  글자는 덱이 선언한 텍스트 언어(`defaultTextStyle`의 `lang`)로 쓰고, 선언이 없거나 빌더에 그 언어의 문구가 없으면 영어(「#No such
  slide」)로 쓴다. 문구는 `typeslides-registry`의 `strings/<언어>/structure.ftl`에 있다.
- `Footnote`와 `SlideRef`의 런 props는 `R`의 props에서 글자(`t`)와 하이퍼링크(`href`)를 뺀 것이다(`size`, `bold`, `color`, `rPr` 등).
  번호 런의 서식이 되며, 위 첨자(`baseline`)와 「#참조 없음」의 붉은색은 런 props에 쓴 값보다 우선한다. 글자의 서식을 정하는
  컴포넌트(`QuoteBlock`, `SourceNote` 등)에 든 두 컴포넌트는 `R`처럼 그 서식을 받는다.
- 덱 밖에서 전개한 호출(디자인 미리 보기)은 빈 덱 구조를 읽는다. `Footnote`의 번호와 `SlideRef`의 번호는 `*`로 쓰고, `SlideRef`는
  하이퍼링크를 쓰지 않는다.
- PPTX에는 계산한 글자와 하이퍼링크가 남는다. PPTX에 슬라이드 참조 필드가 없으므로 PowerPoint에서 순서를 바꾸면 숫자는 그대로다.

### 전개와 메모

- 구조 컴포넌트의 전개는 `Registry::expand_with(call: &Node, structure: &DeckStructure, here: Option<&str>) ->
  Result<(Node, StructureReads), Box<Diagnostic>>`이고, 전개가 읽은 구조 값(`StructureRead`: 섹션 목록과 각 섹션 첫 슬라이드의
  번호, 어느 키의 섹션, 어느 키의 번호와 제목, 없는 슬라이드를 가리킬 때 쓰는 글자, 어느 각주의 번호, 어느 키의 각주 목록, 모든
  각주)과 그 답을 `StructureReads`로 돌려준다. `here`(호출이 놓인 슬라이드의 키)를 읽은 전개는 그 키도 함께 남긴다.
- registry의 전개 메모(`Expansions`)는 최상위 요소의 손자(섹션이 있는 덱의 슬라이드, 섹션이 없는 덱의 슬라이드 안 요소)마다
  `StructureReads`를 보관하고, 다음 빌드의 덱 구조에서 읽은 값마다 같은 답이 나오고 같은 `here`에 놓이면 그 전개를 다시
  만들지 않는다. 슬라이드 메모는 전개한 노드를 비교하므로, 전개를 다시 쓰지 않은 슬라이드는 다시 빌드하지 않는다. 그래서 글자
  입력처럼 구조를 바꾸지 않는 편집은 구조 컴포넌트가 있는 다른 슬라이드를 다시 빌드하지 않고, 제목을 고치면 그 제목을 읽는
  `SlideRef`가 있는 슬라이드만 함께 다시 빌드한다.
- 덱 구조의 섹션과 슬라이드는 평가한 트리의 최상위에서 읽는다. 각주, 제목 글자, `Footnotes`와 `SourceList`의 유무, `Agenda`의 수는 손자마다
  모아 그 손자의 전개와 함께 보관하고, 다음 빌드에서 그 손자를 그대로 가져오면 다시 모으지 않는다. 덱 구조는 손자별 목록을
  슬라이드 순서대로 이어 만든다.

### 출처

계산한 번호는 출처가 없는 계산 값(`value_source`의 `Chip::Computed { reason: Structure }`)이다. `Agenda`가 쓴 섹션 이름은
`literal_of`가 덱 모듈의 `Section` `name` 리터럴을 돌려준다. `Footnote`의 글자는 자식 리터럴이다. `value_source`는 구조
컴포넌트 요소에서 다음 값 경로를 받는다.

| 요소 | 값 경로 | 출처 |
| --- | --- | --- |
| `Agenda` | `items.<i>` | 섹션 `i`의 `Section` `name` 리터럴 |
| `Footnotes`, `SourceList` | `items.<i>` | 목록 `i`번째 각주의 `Footnote` 가운데 덱에서 처음으로 글자를 쓴 것의 글자 리터럴 |
| `Agenda`, `Footnotes`, `SourceList` | `items.<i>.number` | 계산 값 |
| `Footnote` | `number` | 계산 값 |
| `SlideRef` | `text` | 계산 값 |

`Agenda`, `Footnotes`, `SourceList`가 쓴 글에서 계산한 번호가 놓인 문단과 문자 범위는 `typeslides_registry::structure::written_numbers`가 돌려준다. `Agenda`가 쓴 섹션 이름의 문단과 문자 범위는 `written_names`가 돌려준다. 슬라이드에 놓인 `Agenda`의 수는 덱 구조의 `SlideEntry::agendas`이고, `agendas_in`은 그 호출을 돌려준다.

### 진단

덱 구조의 검사는 슬라이드마다 손자별로 모은 값을 읽고, 전개가 끝난 뒤 진단을 낸다.

- `SlideRef`의 `to`가 덱에 없는 키면 그 호출의 `to`에 `reference-dangling` 오류이고, `expected`는 덱 슬라이드 키 가운데 가까운
  것이다. 이 오류는 빌드와 내보내기를 막지 않는다. 끊어진 곳에 「#참조 없음」을 쓰므로 읽는 사람이 알 수 있기 때문이다. 그 호출은
  하이퍼링크를 쓰지 않으므로, 패키지 관계 검사가 같은 키를 한 번 더 보고하지 않는다.
- 각주가 있는 슬라이드에 `Footnotes`가 없고 덱에 `SourceList`도 없으면 그 슬라이드에 `footnote-unplaced` 경고다.
- `Agenda`의 `highlight`가 `"current"`와 `"none"`이 아니면서 덱의 어느 섹션 이름과도 같지 않으면 그 호출의 `highlight`에 `agenda-highlight-unknown` 경고이고, `expected`는 덱의 섹션 이름이다. 이 경고는 `Agenda`의 전개가 내므로, 섹션 이름이 바뀌거나 `highlight`가 고쳐지면 그 `Agenda`가 있는 슬라이드만 다시 전개하며 경고도 다시 계산한다.
- 덱의 `Footnote`가 슬라이드 글자 밖(발표자 노트, 마스터, 슬라이드 레이아웃, `Presentation`의 자식)에 있으면 그 호출에
  `child-not-allowed`다.

## 덱 용어집

### 형식

```json
{
  "terms": [
    { "use": "매출", "avoid": ["수익", "매상"], "note": "손익계산서의 매출액", "translations": { "en": "revenue" } },
    { "use": "TypeSlides", "avoid": ["Typeslides"], "caseSensitive": true, "keep": true }
  ]
}
```

| 필드 | 내용 |
| --- | --- |
| `use` | 쓸 표기. 필수 |
| `avoid` | 같은 뜻으로 쓰지 않을 표기 목록 |
| `note` | 설명 |
| `caseSensitive` | 라틴 문자의 대소문자를 구별하는지. 기본 거짓 |
| `match` | `"word"`(기본) · `"prefix"` · `"substring"` |
| `translations` | 언어 태그(`en`, `ja`)별 번역 표기 |
| `keep` | 언어 변형에서도 바꾸지 않는 표기 |

- `"word"`는 `typeslides-text`의 낱말 경계로 맞춘다. `Hang`과 `Jpan`의 낱말은 용어 뒤에 조사가 붙어도 맞는다. 조사 표는
  언어별 데이터로 `typeslides-text`에 두고 시험이 그 표를 고정한다. `Hans` · `Hant` · `Jpan`의 낱말 경계는 사전 기반 분절이다. 사전은 실행 파일에 넣거나 실행 중에 설치한다. `cjk-dictionary` 기능은 사전을 실행 파일에 넣고(wasm 약 4.5MB) CLI와 데스크톱이 켠다. 켜지 않은 빌드(웹)는 같은 사전을 SHA-256으로 확인한 blob(TypeCORE의 `scripts/build-cjk-dictionary.py`)으로 실행 중에 설치한다(`install_dictionary`). 두 경로는 같은 낱말 경계를 낸다. 사전이 아직 없으면 한자나 가나로 된 용어의 진단은 내지 않고, `typeslides check`의 `glossary_pending`과 `describe_deck`의 `glossary_pending`이 참이 된다. `term-spelling-split`은 한자와 가나가 이어진 구간 전체를 낱말 하나로 세므로 사전이 필요 없다.
- 용어집은 텍스트 런의 글자와, 공용 컴포넌트가 받은 글자 props, 발표자 노트를 검사한다. 원문 주석과 코드 이름은 검사하지
  않는다.

### 진단과 덱 맥락

- `term-variant`: `avoid` 표기가 나왔다. 수정안은 `use` 표기로 바꾸기(제안)다. 표기가 공통 리터럴(상수, 컴포넌트 정의)에서
  왔으면 `call_stack`으로 한 묶음이 된다. `avoid` 표기가 `use` 표기 안에 든 자리는 나온 것으로 세지 않는다.
- `term-translation`: 언어 변형의 번역문이 원문에 나온 용어의 `translations` 표기를 담지 않거나, `keep` 표기를 바꿨다.
  언어 변형 파일은 `variants/language/<아이디>.json`이고, 번역 언어는 설정의 `variants.language`가 그 아이디에 준 `lang`이다
  (설정에 없으면 아이디). `translations`는 `lang` 전체 태그로 찾고, 없으면 `en-US`의 `en`처럼 언어 부분으로 찾는다. 원문에 `use` 표기가
  나온 단위만 검사하고, 진단은 변형 파일의 그 항목에 낸다.
- `term-spelling-split`: 용어집 항목이 없는 두 표기가 정규화(NFKC, 대소문자 접기, 공백 · 붙임표 · 가운뎃점 지우기)하면 같고
  덱에 함께 나온다. 적은 쪽 표기마다 정보 진단을 내고, 수정안은 많은 쪽 표기로 바꾸기(선택)다. 용어집이 없어도 실행한다.
  표기는 낱말 하나이거나 공백 · 붙임표 · 가운뎃점만 사이에 둔 낱말 둘이다. 소문자 표기와, 첫 글자나 낱말마다 첫 글자만 대문자인
  표기(`Revenue`와 `revenue`)는 같은 표기로 센다. 두 표기가 같은 횟수로 나오면 많은 쪽이 없으므로 진단을 내지 않는다. 진단은 그
  표기가 처음 나온 곳에 낸다.
- `glossary-invalid`: 용어집이 스키마에 맞지 않는다. 원문 위치는 용어집 파일의 그 항목이다.
- `describe_deck`은 용어집 전체를 돌려준다. 에이전트는 쓰기 전에 용어를 안다.

## 문서 변형

### 설정

`.typeslides/config.json`의 `variants`가 축과 선택지를 정한다.

```json
"variants": {
  "size": [{ "id": "a4", "label": "A4 유인물", "width": "21cm", "height": "29.7cm", "fit": "contain" }],
  "language": [{ "id": "en", "label": "English", "lang": "en-US" }],
  "audience": [{ "id": "exec", "label": "임원용 10분" }]
}
```

- 축은 `size`, `language`, `audience`이고, 축마다 선택지를 고르지 않은 기본이 있다. 빌드는 `VariantSelection`(축마다 선택지
  아이디 하나 또는 기본)을 받는다.
- `fit`은 `contain`(PowerPoint 「맞춤 확인」, 기본) · `cover`(「최대화」)다.

### 원문의 조건

`Variant`는 자식을 그대로 전개하거나 전개하지 않는 라이브러리 컴포넌트다. props는 `only`와 `except`(축 이름 → 선택지 아이디
목록)이고, 부모가 받는 자식은 무엇이든 받는다.

```tsx
<Variant except={{ audience: ["exec"] }}>
  <DetailSlide />
</Variant>
```

선택은 전개할 때 넘기고 JS 평가에는 넘기지 않는다. 그래서 평가한 트리는 모든 변형에서 같고, 변형을 바꿔도 평가를 다시 하지
않는 슬라이드는 다시 쓸 수 있다.

### 변형 파일

`variants/<축>/<아이디>.json`은 그 선택지에서만 다른 리터럴 값과 번역을 출처 키로 담는다.

```json
{
  "values": {
    "slides/results.tsx#default/Slide[0]/Box[\"kpis\"]@gap": "0.6cm",
    "slides/cover.tsx#default/Slide[0]/Picture[\"logo\"]@frame": { "x": "2cm", "y": "24cm", "width": "5cm", "height": "2cm" }
  },
  "texts": {
    "slides/results.tsx#default/Slide[0]/Title[0]@$text": { "source": "분기 핵심 지표", "text": "Key metrics this quarter" },
    "slides/results.tsx#default/Slide[0]/TextBox[\"summary\"]/P[0]@$text": {
      "source": "매출은 <1>412억</1> 원으로 {balpyoil} 기준이다",
      "text": "Revenue was <1>41.2B</1> KRW as of {balpyoil}"
    }
  }
}
```

- `values`의 값은 리터럴과 같은 종류의 JSON 값이고, 원문에 쓸 TSX 리터럴로 바꿔 넣는다.
- `texts`의 단위는 문단 하나다. 문단 안의 런은 원문 순서대로 `<n>…</n>`, 식 자식(문서 변수, 데이터 참조)은 그 식의 원문
  `{balpyoil}`로 쓴다. 번역은 같은 표시를 같은 수만큼 담아야 하고, 런의 순서는 바꿀 수 있다.
- `source`는 번역할 때의 원문 글자다. 지금 원문과 다르면 `translation-stale` 경고를 내고 번역을 그대로 쓴다.

### 빌드

- 변형을 받는 빌드는 선택한 변형 파일의 값과 번역을 적용한 모듈 사본으로 평가한다. 사본은 출처 키로 찾은 리터럴 범위만
  바꾸고, 사본의 위치를 원문 위치로 바꾸는 위치 대응(`OverlayMap`)을 함께 만든다. 진단과 출처는 원문 위치로 보고하고, 변형
  값에서 온 값은 출처에 그 변형 파일과 키를 더한다.
- 같은 출처 키를 둘 이상의 축이 쓰면 `size`, `language`, `audience` 순서로 적용해 뒤의 값을 쓴다.
- 언어 변형은 번역문 런에 `lang`이 없으면 선택지의 `lang`을 쓴다.
- 크기 변형은 `Presentation`의 슬라이드 크기를 바꾸고, 자유 위치 요소의 `frame`과 최상위에 위치를 지정한 `Box`의 `inset` ·
  `width` · `height`, 마스터와 슬라이드 레이아웃의 개체 틀 틀을 같은 배율로 바꾼다. 배율은 `contain`이면 가로와 세로 비율 가운데
  작은 값, `cover`이면 큰 값이고, 남는 방향은 가운데에 둔다. 글자 크기는 바꾸지 않는다. 그 크기의 변형 값으로 틀을 쓴 요소는
  바꾸지 않는다. `Box` 안은 새 크기에서 다시 배치한다.
- 변형 파일 항목 하나를 바꾸면 그 키가 있는 모듈만 다시 변환하고, 평가한 부분 트리가 바뀐 슬라이드만 다시 빌드한다. 크기
  선택을 바꾸면 모든 슬라이드를 다시 배치한다.

### 내보내기와 질의

- `typeslides export <덱> --variant size=a4,language=en`은 그 조합으로, `--all-variants`는 기본을 포함한 모든 조합을 하나씩 내보낸다.
  파일 이름은 `<덱 이름> (<선택지 이름> · …).pptx`다. 파일에는 저장 시각을 적는다(model.md 「저장 시각」). 한 명령이 쓰는 파일은 모두 같은 시각이다.
  - `--saved-at 2026-01-02T03:04:05Z`를 주면 그 시각을 적고, 같은 덱은 언제나 같은 바이트가 된다. 파일의 바이트나 해시를 비교하는
    스크립트는 이 옵션을 준다.
  - 옵션이 없으면 명령을 실행한 시각을 적으므로 실행할 때마다 `docProps/core.xml`이 다르다.
  - 값은 초까지 적은 UTC 시각(W3CDTF, 끝은 `Z`) 하나만 받는다. 날짜만 적은 값, 시간대 오프셋, 소수 초, 달력에 없는 날짜는 사용법 오류로
    거부하고 파일을 쓰지 않는다.
- `typeslides variants <덱> --json`은 축과 선택지, 선택지마다 변형 값 수, 찾지 못한 키, 번역이 없는 단위와 원문이 바뀐 단위(키와 원문
  글자)를 돌려준다. `describe_deck`은 축과 선택지를 돌려준다.

### 진단

| 코드 | 때 |
| --- | --- |
| `translation-missing` | 언어 변형을 빌드할 때 번역이 없는 단위. 원문 글자로 빌드한다 |
| `translation-stale` | 번역한 뒤 원문 글자가 바뀐 단위 |
| `override-unresolved` | 변형 파일의 키가 지금 원문의 리터럴을 찾지 못함. 원문 위치는 변형 파일의 그 항목이다 |
| `variant-invalid` | `variants` 설정이나 변형 파일이 스키마에 맞지 않거나, 모르는 축 · 아이디, 리터럴과 종류가 다른 값, 표시 수가 다른 번역 |

## 일괄 생성

### 설정

```json
{
  "rows": { "file": "data/고객.xlsx", "range": "고객!A1:F121", "key": "회사명" },
  "variables": { "gogaekIreum": "회사명", "balpyoil": { "column": "일자", "format": "yyyy-mm-dd" } },
  "variants": [{ "language": "ko" }, { "language": "en" }],
  "name": "{회사명} 제안서 ({변형})",
  "formats": ["pptx", "pdf"],
  "out": "../분기 보고 데이터별 파일",
  "existing": "overwrite",
  "only": ["한빛상사", "미래물산"]
}
```

- `rows.range`는 셀 범위(`고객!A1:F121`), 표나 정의된 이름, 시트 이름 뒤에 `!`만 쓴 시트 전체(`고객!`, 빈칸이 있는 이름은
  `'고객 목록'!`) 가운데 하나이고, 비워 두면 첫 시트 전체다. 셀 범위 바로 아래에 값이 있는 행이 있으면 `batch-range-below` 경고를 낸다.
- `variables`는 문서 변수의 코드 이름 → 열 이름, 또는 열 이름과 `format`(날짜 변수의 표시 형식, 또는 수 셀을 글자 변수에 쓸 때의 숫자
  서식)이다. 대응하지 않은 변수는 덱의 값을 쓴다.
- 행의 값은 변수 종류로 바꾼다. 바꿀 수 없으면 그 행의 `batch-value-type` 오류이고 그 행은 만들지 않는다. 빈 셀과 Excel 오류 값
  셀은 어느 종류로도 바꿀 수 없다.
  - 글자 변수: 셀의 글자. 수 셀에 `format`이 있으면 Excel 숫자 서식의 부분집합(「데이터 원본」과 같은 규칙)으로 쓴 글자다.
  - 수 변수: 수 셀이나 수로 읽히는 글자. 수 변수는 수 그대로를 담으므로 대응에 `format`을 쓰면 `batch-invalid`다.
  - 날짜 변수: 날짜 셀이나 `yyyy-mm-dd` · `yyyy/mm/dd` · `yyyy. m. d.`로 쓴 글자. 대응의 `format`, 없으면 변수의 표시 형식이
    날짜 변수의 표시 형식이 된다. 월은 `M` 또는 `m`이다.
- `variants`는 문서 변형 조합의 목록이고, 행마다 조합 하나에 파일 하나를 만든다. `name`의 `{변형}`은 조합 이름(선택지 아이디를 `size`,
  `language`, `audience` 순서로 `-`로 이은 글자)이 된다. 조합이 없으면 `default` 하나다. 조합이 둘 이상이면 `name`에 `{변형}`이
  있어야 하고, 이름이 같은 조합은 함께 쓸 수 없다. 어느 쪽이든 한 행의 파일이 같은 이름이 되므로 `batch-invalid`다.
- `name`의 `{열 이름}`을 행 값으로 바꾸고, 파일 이름에 쓸 수 없는 글자는 `_`로 바꾼다. 두 행이 같은 파일 이름을 만들면 두 행 모두
  `batch-name-duplicate` 오류이고 번호를 붙이지 않는다. 한 키에 행이 둘인 것은 데이터 오류이고, 번호를 붙이면 그 오류가 숨기 때문이다.
- `out`은 덱 폴더 기준 경로이고 덱 폴더 밖이어야 한다. 덱 폴더 안을 가리키면 `batch-invalid`다.
  설정 파일의 `out`은 덱 폴더를 담은 폴더 안까지만 가리킬 수 있다. 절대 경로나 그보다 먼 위치(`../../x`)는 `batch-invalid`이고, 덱 폴더를 받은
  사람의 컴퓨터에서 덱이 파일을 쓸 위치를 정하지 못하게 하려는 것이다. 그 밖의 위치는 명령줄의 `--out`으로 정한다.
- `existing`은 결과 폴더에 같은 이름의 파일이 있을 때의 처리다. `overwrite`(기본)는 덮어쓰고 `skip`은 건너뛴다. 이름이 다른 파일은
  건드리지 않고, 날짜별 하위 폴더를 만들지 않는다. 같은 설정을 다시 돌리면 지난 파일을 그 자리에서 바꾸기 위해서다.
- `only`는 일부 실행의 행 키 목록이다. 있으면 그 행만 검사하고 만든다.

### 명령

```
typeslides batch <덱> [--check] [--rows <시작>-<끝>] [--only <키>…] [--existing overwrite|skip] [--out <폴더>] [--include-held <키>…]
         [--saved-at <시각>] [--ui-language en|ko] [--json]
```

1. 모든 행을 먼저 검사한다. 행마다 변수 모듈의 리터럴을 그 행의 값으로 바꾼 사본으로 빌드하고 검토 진단까지 모은다. `Memo`가
   변수를 쓰지 않는 슬라이드를 앞 행의 빌드에서 그대로 가져온다.
2. 행의 상태는 오류 심각도 진단이 있으면 `error`, `layout-overflow` · `layout-overlap` ·
   `translation-missing` 경고가 있으면 `held`, 그 밖에는 `ok`다.
3. `--check`가 없으면 `ok` 행과 `--include-held`로 고른 `held` 행만 형식마다 파일을 쓴다. 같은 이름의 파일은 `existing`대로
   덮어쓰거나 건너뛰고, 건너뛴 파일은 보고서에 `skipped`로 적는다. `--only`와 `--existing`은 설정의 `only` · `existing`보다 우선한다.
4. 보고서는 행마다 데이터 행 번호, 키 값, 상태, 진단, 만든 파일이다. 진단에는 코드, 슬라이드 키와 번호, 요소의 경로 · 컴포넌트 · 글자,
   넘친 길이, 그 값이 온 문서 변수를 적는다. 문서 변수는 값이 들어가지 못한 변수이거나, 행을 보류한 진단의 요소에 쓰인 글자를 준 변수다.
   만들지 않은 행이 있으면 종료 코드 1로 끝난다.

행마다 진단 요약만 보관하고 빌드는 다음 행 전에 놓는다. 같은 덱, 데이터 파일, 설정, 저장 시각은 같은 파일을 낸다.
PPTX 파일마다 적는 저장 시각은 `export`와 같은 규칙을 따른다(「내보내기와 질의」의 `--saved-at`).

- 행 하나를 검사하고 그 파일을 쓰는 일이 실행의 한 단계다(`BatchRun::step`). 명령은 단계를 끝까지 실행하고, 앱은 단계 사이에 진행한 행
  수를 표시하고 중단 요청을 받는다. 스레드가 없는 웹은 프레임 사이에 한 단계씩 실행한다. 어느 쪽이든 같은 단계를 실행하므로 만드는 파일이
  바이트 단위로 같다. 중단하면 그때까지 쓴 파일은 남고, 보고서는 끝난 행만 담는다.
- 앱은 모든 행을 검사한 뒤 만들 파일을 고르게 하고, 고른 파일(행 번호와 조합 이름)만 다음 실행에 넘긴다(`BatchOptions::chosen`). 이
  실행은 고른 `held` 행의 파일도 쓴다. 검사 결과에서 만든 행을 이 실행의 결과로 바꾼 보고서(`BatchReport::over`)는 명령 한 번으로 만든 보고서와 같다.
- 변수를 읽지 않는 슬라이드의 진단은 여러 행이 레코드 하나를 함께 가리킨다. 덱 자체의 경고는 행이 많아도 레코드를 한 번만 만든다.
- 행의 값을 넣은 변수 모듈(`Prepared::row_module`)은 검사와 앱의 행 미리 보기가 함께 쓴다. 변수 종류로 바꿀 수 없는 값은 덱의 값을 그대로
  두고 `batch-value-type`으로 알린다.
- `--rows`의 번호는 데이터 파일의 행 번호(보고서의 행 번호와 같다)이고, `--out`은 명령을 실행한 폴더 기준 경로다. `--out`이 가리키는
  폴더도 덱 폴더 안이면(심볼릭 링크를 따라간 위치 포함) `batch-invalid`다.
- 행 하나는 변수 모듈만 앞 행과 다르므로, 한 행은 그 파일 하나가 바뀌었다고 알린 증분 빌드 하나다. 변수를 읽지 않는 슬라이드는
  앞 행의 빌드에서 가져온다. 시험이 각 행의 파일이 그 행의 값으로 전체 빌드한 파일과 같은지, 변수를 읽지 않는 슬라이드를 다시
  쓰지 않는지 확인한다.
- 명령이 보여 주는 도움말 · 오류 · 보고서의 문구는 `--ui-language`(`en` 기본, `ko`)의 언어로 `apps/cli/strings/<언어>/batch.ftl`에서
  가져오고, 키는 바뀌지 않는 식별자(`batch-status-held`, `batch-code-batch-invalid`)다. 진단 레코드의 `message`는 에이전트가 읽는
  영어 문장으로 남는다. 시험이 두 언어가 같은 키와 메시지 변수(`{ $count }`)를 갖는지, 명령이 쓰는 키가 모두 있는지 확인한다.

### 진단

`batch-invalid`(설정이 스키마에 맞지 않거나, 모르는 변수, 머리글에 없는 열, 수 변수의 대응에 쓴 `format`, 여러 조합의 `name`에 없는
`{변형}`, 이름이 같은 조합, 덱 폴더 안의 `out`, `only`에 없는 키), `batch-value-type`(행 값을 변수 종류로 바꿀 수 없음, 행마다), `batch-name-duplicate`(다른 행과 같은 파일 이름, 두 행 모두 오류이고
`expected`는 다른 행의 번호), `batch-range-below`(셀 범위 바로 아래에 값이 있는 행, 경고)이다. 행 범위의 데이터 진단은 「데이터 원본」과 같다.

## 원고 쪽 나눔

긴 원고(부록, 본문 장)를 쪽 슬라이드에 나누어 담는다. 원고의 문단을 쪽마다 본문 상자 하나에 넣고, 덱을 빌드해 상자를 재고,
모든 쪽이 상자에 들어가고 마지막 쪽을 뺀 모든 쪽이 가득 찰 때까지 쪽 나눔을 옮긴다. 결과는 덱이 가져오는 TSX 모듈이다. 빌드는
이 모듈을 다른 원문과 똑같이 읽으므로, 쪽 나눔은 빌드 단계가 아니라 빌드 앞에 실행하는 명령이다.

### 설정

```json
{
  "flows": [
    { "id": "appendix", "manuscript": "text/appendix.md", "module": "flow/appendix.tsx", "element": "flow" }
  ],
  "maxRounds": 40
}
```

| 필드 | 뜻 |
| --- | --- |
| `flows[].id` | 쪽 슬라이드 키의 접두어. 쪽 슬라이드의 키는 `<id>-1`, `<id>-2`, ...다. `A-Z a-z 0-9 _ -`로만 쓰고 흐름마다 다르다 |
| `flows[].manuscript` | 원고 파일의 덱 경로. 빈 줄이 문단을 나누고, 문단 안의 줄은 공백 하나로 잇는다 |
| `flows[].module` | 쪽 모듈의 덱 경로. `export const pages: string[][]`(쪽마다 문단 목록)를 쓴다 |
| `flows[].element` | 쪽 슬라이드에서 문단을 담는 텍스트 요소의 키. 기본 `flow` |
| `maxRounds` | 흐름 하나에 허용하는 빌드 횟수. 1 이상, 기본 40 |

`manuscript`와 `module`은 덱 폴더 안의 상대 경로다. 절대 경로, 드라이브, 역슬래시, 빈 부분, `.`과 `..`은 받지 않고,
`module`은 원고가 아닌 `.tsx` 파일이다. 어긋나면 아무것도 빌드하거나 쓰기 전에 오류다. 쪽 모듈과 캐시 파일은 경로의
폴더나 파일 가운데 심볼릭 링크가 있으면 쓰지 않는다. 링크를 따라 덱 밖에 쓰지 않기 위해서다. 쪽 모듈의 머리 주석은 원고
경로를 JSON 문자열 리터럴로 쓰고, 문단은 줄 구분 문자(U+2028, U+2029)까지 이스케이프한 리터럴로 쓴다.

덱은 `pages`를 쪽 슬라이드로 바꾼다. 아래 예의 `content`는 덱의 본문 슬라이드 레이아웃 아이디(`typeslides describe`)로 바꾼다. 상자는 크기가 고정되어야 한다. 도형 크기 조정(`spAutoFit`)이나 텍스트 축소(`normAutofit`)를 쓰는 상자는 넘치지
않으므로, 배치 보고의 `autofit`이 `none`이 아닌 쪽 상자를 만나면 그 요소와 슬라이드를 알리는 오류로 멈춘다.

```tsx
import { pages } from "../flow/appendix";

{pages.map((paragraphs, i) => (
  <Slide layout="content" key={`appendix-${i + 1}`}>
    <Placeholder key="flow" type="body">{paragraphs.map((t) => <P><R>{t}</R></P>)}</Placeholder>
  </Slide>
))}
```

### 수렴

한 번의 빌드를 한 회로 센다. 잰 값은 배치 보고의 `TextReport`(`lines`, `capacity`, `overflow_lines`)다. 상자의 수용 줄 수는
텍스트가 넘칠 때만 알 수 있다.

1. 원고 전체를 첫 쪽에 넣고 잰다. 넘치지 않으면 한 쪽으로 끝난다. 넘치면 그 상자의 수용 줄 수를 얻는다.
2. 문단마다 차지하는 줄 수를 얻는다. 문단은 혼자 줄을 나누므로, 1단계에서 첫 쪽 상자가 나눈 문단별 줄 수(문단 안
   기준선 사이 간격 수에 1을 더한 값)가 그 문단만 한 쪽에 넣었을 때의 줄 수와 같다. 첫 쪽의 문단 수가 원고의 문단 수와 같으면
   이 값을 쓰고, 다르면(덱이 상자에 문단을 더 넣은 경우) 문단마다 한 쪽씩 넣고 잰다.
3. 이후 쪽 나눔은 탐욕 배치다. 각 쪽은 문단 범위가 들어간다고 잰 값이 있으면 그 값으로, 없으면 문단 줄 수의 합과 수용 줄
   수로 추정해 들어가는 동안 문단을 받는다. 잰 값은 텍스트 사각형의 크기와 문단 범위로 기록하므로, 크기가 같은 쪽은 잰 값을
   함께 쓴다. 같은 첫 문단에서 들어간다고 잰 범위 안의 범위는 들어가고, 넘친다고 잰 범위를 포함하는 범위는 넘친다.
4. 쪽 가운데 아직 재지 않은 범위가 있으면 그 쪽 나눔을 빌드해 잰다.
5. 모든 쪽이 들어가면 다음 문단을 더해도 넘치는지 확인한다. 홀수 쪽과 짝수 쪽을 번갈아, 해당 쪽마다 다음 쪽의 첫 문단을 더해
   빌드한다.
6. 모든 쪽이 들어가고 마지막 쪽을 뺀 모든 쪽이 다음 문단을 더하면 넘친다고 잰 값이 있으면 수렴이다.

매 회는 전에 재지 않은 범위를 하나 이상 재므로 회 수는 유한하다. 문단 하나만으로 상자를 넘치면 어떤 쪽 나눔으로도 정리되지
않으므로 즉시 멈추고 그 쪽을 알린다. 원고에서 문단을 나눠야 한다.

회마다 범위를 아직 재지 않은 첫 쪽부터 마지막 쪽까지만 잰다. 그 앞 쪽은 이미 잰 범위 그대로 빌드되므로 다시 재지 않는다.
문단마다 한 쪽씩 넣는 빌드만 모든 쪽을 잰다. 회마다 재는 값은 상자의 줄 수와 크기뿐이다. 검토를 실행하지 않고, 대체된
글꼴 계열의 추출 표 행으로 텍스트를 다시 재는 일(`font-substituted`가 읽는 줄 수)도, 넘친 텍스트가 들어가는 글자 크기를
반으로 나누어 찾는 일도 하지 않는다.

흐름은 서로의 입력이 아니므로(「캐시」의 맥락 키) 여러 흐름을 동시에 나눈다. 흐름마다 다른 흐름의 쪽 모듈을 실행 전
그대로 두고, 아직 쪽 모듈이 없는 흐름은 원고 전체를 한 쪽에 넣은 모듈로 두어 덱이 빌드되게 한다. 스레드마다 분석기와
덱 파일 사본을 따로 두고, 보고, 쪽 모듈, 캐시는 설정의 흐름 순서로 모은다. 그래서 결과는 스레드 수와 상관없이 같다.
실패한 흐름이 있으면 설정 순서로 첫 흐름의 오류를 돌려준다.

### 캐시

수렴한 쪽 나눔만 `.typeslides/paginate/<id>.json`에 캐시한다. 캐시에는 맥락 키, 쪽마다 문단, 쪽마다 텍스트 사각형의 크기,
넘친 상자에서 잰 수용 줄 수, 문단마다 혼자 놓고 잰 줄 수, 파일 키를 담는다.

**맥락 키**는 원고를 뺀, 쪽 측정이 읽은 것 전부의 SHA-256이다. 수렴한 쪽 모듈을 넣고 평가한 덱에서 읽는다.

- 쪽 슬라이드(키가 `<id>-<n>`인 `Slide`)와 슬라이드가 없는 하위 트리(마스터, 레이아웃)의 평가된 노드: 컴포넌트, 키,
  속성, 자식과 텍스트. 원문 위치는 담지 않는다
- 쪽 슬라이드의 상위 노드(프레젠테이션, 구역)의 컴포넌트, 키, 속성. 그 아래 모든 슬라이드가 물려받는다
- `components/`와 `kits/`의 모듈. 빌드가 태그로 그 디자인을 전개하므로 가져오기 없이도 빌드에 쓰인다
- 모듈이 아닌 덱 파일 전부(경로와 바이트): 덱의 글꼴, 그림, 데이터 파일, 덱 설정
- 흐름 설정
- 측정: 추정이면 `estimate`, 앱 글꼴 세트(`$TYPECORE_FONTS`)면 그 폴더 파일마다 경로와 내용의 SHA-256. 글꼴이 같으면
  어느 머신에서나 키가 같다
- `typeslides` 버전

모듈은 평가한 결과로만 키에 반영된다. 다른 슬라이드만 쓰는 모듈, 모든 흐름의 원고와 쪽 모듈, `paginate.json`과 캐시
폴더는 키에 반영하지 않는다. 그래서 한 흐름의 원고를 고쳐도 다른 흐름의 키는 그대로다. 보고의 `key`는 맥락 키와 원고
바이트의 SHA-256이다.

**파일 키**는 버전, 측정, 흐름 설정, 흐름의 원고, 그리고 모든 흐름의 원고와 쪽 모듈과 쪽 나눔 파일을 뺀 덱 파일 전부(경로와
바이트)의 SHA-256이다. 파일 키가 캐시와 같으면 덱은 그때와 똑같이 평가되므로 빌드하지 않고 맥락 키가 같다고 본다. 파일
키가 다른 흐름만 캐시의 쪽을 쪽 모듈에 넣고 덱을 한 번 빌드해 흐름마다 맥락 키를 읽는다. 다른 흐름의 쪽 모듈은 키에 반영하지
않으므로, 흐름마다 따로 빌드해 읽은 키와 같다. 맥락 키가 같아 캐시를 쓴 흐름은 새 파일 키를 캐시에 다시 쓴다.

- 맥락 키가 같고 캐시의 문단을 이으면 원고의 문단과 같으면 캐시를 쓴다(`cached`). 파일 키가 모두 같으면 빌드하지 않고, 맥락 키를 읽어야 하는 흐름이 있어도
  실행 전체의 빌드는 한 번이며 아무것도 재지 않는다.
- 맥락 키가 같고 원고가 다르면 이어서 나눈다. 원고에서 처음 바뀐 문단보다 앞에서 끝나고 그다음 문단도 바뀌지 않은 쪽은
  들어가고 가득 찬다고 잰 값을 그대로 쓴다. 문단마다 잰 줄 수는 같은 문단에 그대로 쓰고, 바뀐 문단은 잰 문단의 글자당 줄
  수로 추정한다. 1단계와 2단계를 건너뛰고 3단계부터 진행하며, 수렴 조건은 같다.
- 맥락 키가 다르면 캐시의 쪽 상자 크기, 수용 줄 수, 문단 줄 수를 추정값으로만 쓰고 모든 쪽을 다시 잰다.

`--system-fonts`로 설치된 글꼴을 읽으면 그 목록을 키에 담을 수 없으므로 캐시를 읽지 않는다. 형식이 다른 캐시 파일은 없는
것으로 보고 처음부터 나눈다.

**수렴하지 않은 실행은 아무것도 쓰지 않는다.** 회 한도에 먼저 닿거나 정리할 수 없는 쪽이 있으면 쪽 모듈과 캐시를 실행 전
그대로 두고, 정리되지 않은 쪽(쪽 번호, 슬라이드 키, 이유, 넘친 줄 수, 첫 글자)을 알리고 1로 끝난다. 이유는 `overflow`(상자를
넘침), `not-full`(다음 쪽의 첫 문단이 더 들어갈 수 있음), `paragraph-too-long`(문단 하나가 상자를 넘침), `unmeasured`(이 쪽
문단을 함께 놓고 재지 않음)다. 다음 실행은 이전에 수렴한 캐시에서 이어서 나눈다. 이때 보고의 `key`는 비어 있다.

### 명령

`typeslides paginate <덱> [--max-rounds <n>] [--full] [--jobs <n>] [--ui-language en|ko] [--json]`. `--max-rounds`는 설정의
`maxRounds`를 덮고, `--full`은 캐시를 읽지 않고 다시 나눈다(수렴하면 캐시는 쓴다). `--jobs`는 동시에 나누는 흐름 수다.
흐름마다 덱 전체의 빌드를 따로 두므로 기본은 머신의 스레드 수와 4 가운데 작은 값이다. `--json`의 답은 `catalog/responses/paginate.schema.json`이다.
흐름마다 `status`(`converged` · `cached` · `unconverged`), 회 수, 쪽 수, 쪽마다 문단 수, 캐시 키, 정리되지 않은 쪽을 담는다.
덱이 빌드되지 않거나 쪽 슬라이드나 텍스트 요소가 없으면 오류(`paginate`)로 1을 돌려준다.

한 흐름의 회는 같은 분석기(`Analyser`)로 증분 빌드한다. 회 사이에 바뀌는 파일은 쪽 모듈 하나이므로, 쪽 모듈을 가져오는 모듈과 그
슬라이드만 다시 평가하고, 재는 쪽 가운데 텍스트가 바뀐 슬라이드만 다시 잰다.

### 편집 모드

쪽 나눔은 편집 세션의 편집 경로에 들어가지 않는다. 편집 모드에서 쪽 모듈은 다른 원문과 같은 모듈이고, 쪽 슬라이드의 요소
식별자는 쪽 모듈이 아니라 슬라이드를 만드는 원문의 출처(`key`)에서 온다. 원고 한 글자를 고친 뒤 `typeslides paginate`를 실행하면
맥락 키는 그대로이므로 고친 문단이 든 쪽부터 이어서 나눈다. 다른 슬라이드만 고친 편집은 쪽 슬라이드의 평가 결과를 바꾸지
않으므로 캐시를 그대로 쓴다. 쪽 슬라이드의 꾸밈을 고치면 맥락 키가 바뀌어 모든 쪽을 다시 잰다. 이 명령은 실행할 때만 비용이
들고, 편집 한 번에 더하는 작업은 없다.

## 공용 컴포넌트의 버전

버전은 라이브러리 컴포넌트의 계약과 디자인에 따로 있다. 규칙은 [component-model.md](component-model.md) 「버전」이 정하고, 이 절은 덱
설정과 질의를 정한다.

- 계약 레코드와 디자인 레코드에 `version`(1부터)과 `changes`(버전마다 변경 요약, 속성 이름 바꾸기, 없앤 속성, 값 대응)를 둔다. 변경
  요약은 영어이고 에이전트가 읽는다.
- registry는 공개한 모든 버전의 계약과 디자인을 남기고, 공개한 버전의 파일과 전개 함수는 고치지 않는다. 내장 디자인의 전개는
  `expand(component, design, version, props)`다.
- 덱은 `.typeslides/config.json`의 `library`로 버전을 고정한다. 키는 계약이면 `<컴포넌트>`, 디자인이면 `<컴포넌트>/<디자인>`이고 값은
  버전이다. 팀 컴포넌트의 값은 `{ "team": "<라이브러리 이름>", "version": <버전> }`이고, 빌드는 이 항목을 버전 고정으로 쓰지 않고
  덱의 `components/<컴포넌트>/` 복사본을 문서 컴포넌트로 평가한다(component-model.md 「버전」). 고정하지 않은 계약과 디자인은 버전 1로 빌드한다. registry에 없는 컴포넌트 · 디자인 · 버전을 고정한 덱(더 새 빌더로
  쓴 덱)은 `.typeslides/config.json`의 그 키에 `library-version-unknown` 오류를 낸다. `expected`는 registry가 가진 가장 새 버전이다.
- 덱이 쓰는 컴포넌트의 계약이나 그 디자인에 고정한 버전보다 새 버전이 있으면 그 컴포넌트를 처음 쓴 곳에 `library-update-available`
  정보를 하나 낸다. 고정하지 않은 계약과 디자인은 버전 1로 고정한 것으로 본다. `expected`는 계약과 디자인별 새 버전마다
  `<키>@<버전>: <변경 요약>` 한 줄이다.
- 덱이 고정한 계약 버전으로 쓸 수 없는 디자인을 쓰면 그 호출에 `design-needs-contract` 오류를 낸다. `actual`은 고정한 계약 버전,
  `expected`는 필요한 계약 버전이다.
- `upgrade_edits(deck, component, to)`는 계약과 덱이 쓰는 그 컴포넌트 디자인들의 버전을 바꾸는 편집과 쓴 곳 호출마다 속성 이름
  바꾸기 · 값 대응 편집을 돌려주고, 없앤 속성을 쓴 곳은 손으로 고칠 곳으로 돌려준다. CLI는
  `typeslides upgrade-components <덱> [--component <이름>] [--check]`다.
- 시험: 모든 버전의 계약과 디자인으로 카드 예제를 빌드한 그리기 목록 해시를 커밋하고 비교한다. 버전을 더하면서 `changes` 항목을 쓰지
  않으면 실패한다.

## 두 빌드의 요소 차이

`deck_diff(a: &Built, b: &Built) -> DeckDiff`는 슬라이드를 키로, 요소를 요소 식별자(출처에서 만든 `NodeId`, 키가 있으면 키)로
짝짓고, 슬라이드마다 더한 요소, 지운 요소, 바뀐 요소를 돌려준다.

- 바뀐 요소의 차이는 `same_deck`과 같은 정규형 XML 비교의 `Difference`(필드 경로, 이전 값, 지금 값)이고, 요소 경로 아래의
  상대 경로로 묶는다. 부모나 형제 순서가 바뀐 요소는 「옮김」으로 함께 적는다.
- 빌드 입력의 해시가 같은 슬라이드는 비교하지 않는다. 그래서 비용은 다른 슬라이드의 수에 비례한다.
- 바뀐 필드마다 `b`쪽 값의 출처(`literal_of`)를 함께 돌려준다: 리터럴(출처 키와 쓰인 곳 수), 데이터 참조, 계산 값, 변형 값.

되돌리기와 되살리기 질의는 이 차이에서 원문 편집을 만든다.

| 질의 | 결과 |
| --- | --- |
| `restore_edits(now, then, element)` | 요소의 바뀐 필드마다 지금 값의 출처 리터럴에 그때 값을 쓰는 `AstEdit`. 출처가 계산 값이나 데이터 참조인 필드는 편집 없이 이유로 돌려준다 |
| `revive_edit(now, then, element)` | 그때의 요소 JSX를 지금 원문의 같은 부모에서 같은 앞 형제 뒤(없으면 부모 끝)에 넣는 편집 |

CLI는 `typeslides diff <덱 A> <덱 B> --json`, MCP 도구는 `deck_diff`다.

## 돌아온 PPTX의 대응

내보내기는 슬라이드의 `p14:creationId`를 슬라이드 키에서, 요소의 `a16:creationId`를 `NodeId`에서 만든다([model.md](model.md)
「식별자」). PowerPoint는 사용자가 고친 도형의 `a16:creationId`를 유지한다.

- `import_against(pptx, now: &Built)`는 PPTX를 가져오면서 `creationId`가 지금 덱 요소의 값과 같은 요소에 그 요소의 키를 준다.
  짝이 없는 요소는 가져오기의 키 규칙으로 키를 받는다.
- `pptx_changes(now, returned) -> PptxChanges`는 `deck_diff(now, returned)`의 차이를 지금 원문의 편집으로 바꾼다. 바뀐 필드는
  출처 리터럴을 고치는 `AstEdit`이 되고, 더한 도형은 슬라이드 끝의 자유 위치 요소(가져온 기본 컴포넌트 TSX), 지운 요소는 요소
  삭제가 된다.
- 바꿀 수 없는 차이는 이유와 함께 `unmappable`로 돌려준다: 계산 값(`Computed`), 데이터 참조(`DataReference`), 배치가 위치를
  정하는 요소의 위치 · 크기(`LayoutPlaced`), 보존된 요소의 안쪽(`Preserved`), 작성 컴포넌트가 없는 필드(`Unsupported`).
  `LayoutPlaced`는 「배치에서 빼고 그 위치에 두기」 편집을 함께 제안한다.

CLI는 `typeslides diff <덱> <파일.pptx> --json`이다.

## 패턴 적용

| 질의 | 결과 |
| --- | --- |
| `slide_content_units(built, slide)` | 슬라이드 내용의 단위 목록: 제목, 부제, 글 항목(문단이나 목록 항목), 수치(값과 이름표), 차트, 표, 그림, 인용. 단위마다 역할 종류와 표준 역할 이름([component-model.md](component-model.md) 「역할 어휘」), 요소 경로, 출처 키, 글자 |
| `pattern_candidates(built, slide)` | 단위를 역할에 받을 수 있는 패턴과 그 디자인 목록. 대상 덱에 다시 배치한 수용량으로 넘치지 않고 옮기는 단위 수, 계획 의도와의 일치 순서로 정렬한다 |
| `pattern_fill(pattern, design, mapping)` | 대응(단위 → 역할, 발표자 노트, 자유 위치로 남기기, 버리기)대로 역할 값을 채운 패턴 호출과, `pattern_layout`이 고른 `layout`을 쓴 슬라이드 모듈 TSX. 슬라이드 키와 발표자 노트는 그대로 둔다 |

출력은 `typeslides_author::print_deck`의 출력기로 쓴다. MCP 도구는 `pattern_candidates`, `pattern_fill`이다.

## 가져오기 정리 항목

`restructure_suggestions(built) -> Vec<Suggestion>`은 가져온 표시가 남은 모듈에서 재작성 후보(정리 항목)를 찾는다. 정리 항목은
적용하거나 건너뛰는 것이고, 수락하거나 거절하는 변경 제안과 다르다. 항목마다 종류, 대상
요소 키, 같음 등급, 가장 큰 이동 거리(작성 단위), 원문 편집, 적용하면 모듈의 잔여가 모두 사라지는지를 담는다.

| 종류 | 후보 | 등급 |
| --- | --- | --- |
| `component` | R12의 반복 문턱에 못 미치거나 몇 값만 다른 같은 형태의 요소들. 다른 값을 props로 둔 작성자 컴포넌트 | P1이 증명하면 A |
| `layout` | R13의 P2에서 떨어진 구간 가운데 간격과 크기의 차이가 허용 거리 안인 것. 간격을 하나로 맞춘 `Box` | 등급 없음(이동 거리를 적는다) |
| `theme-colour` | R11b | 정규화 |
| `inherit` | R10 | C |
| `normalise` | `dirty`, `smtClean`, `err`, `lang` 지우기 | 정규화 |

허용 거리는 덱 정책의 `alignmentTolerance`이고, 정책이 없으면 가져오기 설정의 `layoutTolerance`(기본 0.1cm)다. 정리 항목은
슬라이드마다 계산해 슬라이드 빌드 해시로 캐시한다. CLI는 `typeslides suggest <덱> [--settings <가져오기 설정>] --json`이고 `layoutTolerance`를 가져오기 설정 파일에서 읽는다. MCP 도구는 `restructure_suggestions`다.

## 증분 검토

`typeslides-doc`의 `ReviewMemo`는 검토 진단을 빌드마다 처음부터 계산하지 않는다.

- 슬라이드 하나 안에서 계산하는 진단(대비, 대체 텍스트, 제목, 읽기 순서, 머리글 행, 구성)은 슬라이드 결과로 보관하고,
  `Memo`가 다시 쓴 슬라이드는 결과도 다시 쓴다. 슬라이드 결과는 슬라이드의 키와 해시(`Built::slide_hashes`)로 찾는다.
- 덱 전체를 비교하는 진단은 슬라이드별 기여를 보관한다: 개체 틀 값(`style-divergent`), 글자 크기(`size-unanchored`),
  구조 지문(`repetition-run`), 제목 글자(`slide-title-duplicate`), 글꼴 대체 줄(`font-substituted`), 대비(`contrast-`).
  기여는 다시 빌드한 슬라이드의 것만 새로 만든다. 진단마다 판정 결과를 보관하고, 다시 빌드한 슬라이드의 기여가 그
  진단이 읽는 부분에서 달라졌거나 슬라이드 목록과 순서가 바뀐 진단만 보관한 기여로 다시 판정한다. 판정은 슬라이드를
  읽지 않으며 비용은 기여 수에 비례한다. 진단 문장에 덱 전체의 횟수가 들어가므로 기여 하나가 바뀌면 같은 묶음의 진단
  문장이 모두 바뀔 수 있다.
- 용어 검토(`TermReview`)는 슬라이드별 글자와 표기를 보관하고 표기별 위치를 덱 전체로 모아 둔다. 다시 빌드한
  슬라이드만 다시 읽고, 그 슬라이드가 쓴 표기(`term-`)만 다시 판정한다.
- 덱 정책이나 용어집을 바꾸면 보관한 기여로 모든 판정을 다시 한다. 슬라이드는 다시 빌드하지 않는다.
- 계획 파일 검사(`PlanMemo`)는 계획 파일을 바이트가 바뀔 때만 다시 읽고, `plan-slide-missing`은 덱의 슬라이드 키나
  그 순서가 바뀔 때만 다시 찾는다. 슬라이드 제목은 키와 해시로 보관한다.
- 진단의 위치를 정할 때는 그 진단이 있는 슬라이드의 요소 위치만 읽는다. 슬라이드 하나 안의 진단은 위치를 정한 결과를
  보관하고, 슬라이드를 다시 검토했거나 순서가 바뀌었거나 빌드가 그 슬라이드의 요소 위치를 새로 쓴 경우에만 다시 정한다.
- 편집기가 소유한 빌드를 검사하는 `typeslides-lang`의 `Checker`는 진단마다 만든 수정안을 그 진단이 가리키는 파일의
  바이트와 함께 보관하고, 파일이 그대로인 진단의 수정안은 다시 만들지 않는다. 바뀐 파일은 모듈이 아닌 파일(글꼴, 미디어,
  설정, 계획, 용어집)만 다이제스트로 구분한다. 검사는 모듈 내용을 빌드 결과로만 읽고, 검사가 보관하는 것은 슬라이드
  해시로 찾기 때문이다.
- 편집 하나 뒤의 검사에서 슬라이드를 읽는 일은 덱 크기와 무관하다. 다시 검토하는 슬라이드, 용어 검토로 읽는 슬라이드, 제목을 읽는
  슬라이드가 각각 편집한 슬라이드 하나이고, 수정안은 편집한 파일에 있는 진단의 것만 다시 만든다. 덱 크기에 비례하는
  일은 슬라이드 키와 해시를 훑는 일, 편집으로 기여가 달라진 덱 전체 비교 진단의 판정, 보고서의 진단 목록을 모으는
  일이다.
- `Checker::check_stepping`은 같은 검사를 단계로 나누어 실행한다. 한 단계는 읽을 슬라이드의 글상자 하나를 측정했을 때, 호출자가 정한
  장수(`Pace`)만큼 슬라이드를 읽고 그 검토를 보관했을 때, 슬라이드 하나의 진단을 결과에 더했을 때, 덱 전체를 비교하는
  진단 하나를 판정했을 때, 용어 검토에서 슬라이드 하나를 읽었을 때 끝난다. `Checker::check`는 같은 단계를 한 번의 호출로 끝까지
  실행하고(`Pace::Whole`), 이때는 읽을 슬라이드의 글상자를 한꺼번에 모아 여러 스레드에서 나란히 측정한다. 두 검사의
  결과와 일의 양은 같다. 읽기 한 번이 공통으로 쓰는 것(글꼴, 캐시 준비, 라이브러리 호출 색인, 쓰지 않는 글자 측정의
  정리)은 읽기를 시작하고 끝낼 때 한 번씩만 하므로, 나누어 읽어도 일의 합은 읽는 슬라이드 수에 비례한다.
- 호출자는 어느 단계에서든 검사를 그만둘 수 있다. 그때까지 읽은 슬라이드의 검토, 글자 측정, 용어 검토는 슬라이드 해시와
  키로 보관되어 있으므로, 다음 검사는 같은 빌드든 편집한 빌드든 읽지 않은 슬라이드와 바뀐 슬라이드만 읽는다. 판정하는
  중에 그만두면 다음 검사가 덱 전체를 비교하는 진단을 모두 다시 판정한다.
- 글상자 하나의 측정(맞춤 크기를 찾는 일 포함), 덱 전체를 비교하는 진단 하나의 판정, 수정안 만들기, 계획 파일 검사,
  용어집이 바뀐 뒤 슬라이드마다 다시 찾는 일, 배치 보고서나 덱 문맥을 함께 요청한 검사의 슬라이드 읽기는 각각 한
  단계이고 더 나누지 않는다.
- 「증분과 전체」 시험은 기록한 편집 세션마다 증분 검토 결과가 전체 검토 결과와 같은지 비교한다. `Checker`의 시험은
  제목을 겹치게 했다 되돌리는 편집, 슬라이드 삽입·삭제·이동, 계획 파일·용어집·`review.kept`·글꼴 파일·마스터
  편집마다 검사 결과가 전체 분석과 같은지 비교하고, 슬라이드 20장과 200장에서 편집 하나가 하는 일의 양을 센다.
  단계로 나눈 검사의 시험은 기능 덱, 진단이 있는 덱, 빌드되지 않는 덱에서 결과와 일의 양이 한 번에 하는 검사와 같은지
  비교하고, 모든 단계에서 한 번씩 검사를 그만둔 뒤 같은 빌드, 슬라이드를 편집한 빌드, 용어집과 덱 설정을 바꾼 빌드를
  검사해 처음부터 검사한 결과와 같은지, 슬라이드를 두 번 읽지 않는지 확인한다.

진단 레코드는 분류 `family`(`layout`, `style`, `composition`, `accessibility`, `terms`, `plan`, `data`, `structure`,
`variants`, `library`, `source`)를 담는다. 읽는 쪽은 이 분류로 진단을 묶는다.

## 질의 경로

| 질의 | CLI | MCP 도구 |
| --- | --- | --- |
| 데이터 원본 목록, 값의 출처, 시트 읽기 | `typeslides data` | `data_sources`, `data_value`, `data_read` |
| 문서 변형 목록과 번역 상태 | `typeslides variants` | `describe_deck`(축과 선택지) |
| 변형 조합 내보내기 | `typeslides export --variant`, `--all-variants` | |
| 일괄 생성 | `typeslides batch` | |
| 공용 컴포넌트 버전 올리기 | `typeslides upgrade-components` | |
| 두 빌드의 요소 차이, 돌아온 PPTX의 대응 | `typeslides diff` | `deck_diff` |
| 패턴 후보와 채우기 | | `pattern_candidates`, `pattern_fill` |
| 가져오기 정리 항목 | `typeslides suggest` | `restructure_suggestions` |
| 출처 키 | | `typeslides-lang`의 `provenance_key`, `resolve_key`(편집기 직접 호출) |

응답 형식은 `typeslides-lang`의 serde 형식이고, JSON 스키마는 `catalog/responses/<질의>.schema.json`에 생성한다.

## 검증

| 검사 | 형식 |
| --- | --- |
| 실수 모음 | 새 진단 코드마다 깨진 형식과 고친 형식의 고정 자료 |
| 데이터 읽기 | CSV(UTF-8, BOM, UTF-16, EUC-KR, Shift_JIS, GB18030), Excel 통합 문서(공유 문자열, 인라인 문자열, 날짜 서식, 1904 날짜 체계, 수식의 저장 값, 정의된 이름), JSON 고정 자료와 기대 값 |
| 서식 문자열 | 서식과 수의 표를 Excel이 표시한 글자와 비교한다. 표는 Excel에서 읽어 커밋한다 |
| 출처 키 | 원문 편집 모음(앞에 형제 끼우기, 키 더하기, 다른 모듈 고치기)을 적용한 뒤 `resolve_key`가 같은 리터럴을 찾는지, 바뀌어야 하는 경우에만 찾지 못하는지 |
| 변형 빌드 | 변형 조합마다 「증분과 전체」, 변형 값을 원문에 쓴 덱과 그 변형의 빌드가 같은 모델인지 |
| 구조 컴포넌트 | 슬라이드 순서 바꾸기, 섹션 이름 바꾸기, 각주 더하기에서 증분 빌드와 전체 빌드가 같고, 구조를 바꾸지 않는 편집은 구조 컴포넌트가 있는 슬라이드를 다시 빌드하지 않는지(다시 빌드한 슬라이드 수를 센다) |
| 일괄 생성 | 같은 입력을 두 번 실행한 출력이 바이트 단위로 같은지, 넘치는 행이 `held`이고 쓰지 않는지 |
| 공용 컴포넌트 버전 | 버전별 그리기 목록 해시 고정 |
| 돌아온 PPTX | 내보낸 PPTX를 PowerPoint에서 고쳐 저장한 고정 자료로 `pptx_changes`가 고친 요소를 찾는지 |
