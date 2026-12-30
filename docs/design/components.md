# TypeSlides 컴포넌트 대응

이 문서는 [model.md](model.md)의 모델 요소마다 어떤 React 컴포넌트(component)와 props로 작성하는지,
무엇을 작성하고 무엇을 상속하는지, 자동 배치가 절대 좌표를 어떻게 기록하는지를 정한다. 누락이
없음을 기계로 확인하는 방법은 [coverage.md](coverage.md)에 있다.

## 컴포넌트의 종류

| 종류 | 정의하는 곳 | 모델과의 관계 |
| --- | --- | --- |
| 기본 컴포넌트 | `typeslides-registry` | 모델 요소의 종류마다 하나다. 값은 props다. 모델 전체를 이 컴포넌트들로 표현할 수 있어야 하고, 완전성 검사의 대상이다 |
| 라이브러리 컴포넌트 | `packages/library`(`@typeslides/library`)의 계약과 디자인. registry는 그 파일에서 생성한 표와 Rust 전개 함수(내장 디자인, 개체 틀 · 애니메이션 컴포넌트)를 둔다. `@typeslides/components`에는 타입 선언과 JSX 런타임을 두고 전개 구현은 두지 않는다 | 빌드 중에 기본 컴포넌트로만 전개된다. 작성을 짧게 할 뿐 표현할 수 있는 범위를 넓히지 않는다 |
| 배치 컴포넌트 | `typeslides-registry` | `Box`. 대응하는 모델 요소가 없고, 자식의 위치와 크기를 계산해 기록한다 |
| 작성자 컴포넌트 | 덱의 원문 | 작성자가 쓴 함수 컴포넌트. JSX 런타임은 등록된 컴포넌트로만 풀리는 함수 컴포넌트만 받는다. 덱이 계약과 디자인으로 선언한 것은 문서 컴포넌트다 |

라이브러리 컴포넌트와 문서 컴포넌트의 계약, 디자인, 디자인 바꾸기, 버전은 [component-model.md](component-model.md)가 정한다.

**모델 요소는 컴포넌트, 값은 prop이다.** [model.md](model.md)의 구분(식별자가 있는 노드와 속성
묶음)을 그대로 따른다. 부모 안에 한 번만 나오고 식별자가 없는 값은 prop이고, 반복되거나 순서에 의미가
있거나 다른 노드가 참조하는 모델 요소는 자식 컴포넌트다. 한 번만 나오고 식별자가 없는 컨테이너라도
자식이 모델 요소이면 컴포넌트로 쓰고, 컨테이너 자신의 값은 그 컴포넌트의 props다. 타이밍(`p:timing`)
과 차트의 그림 영역(`c:plotArea`)이 이 경우다. TSX 출력기도 같은 규칙으로 출력한다.

## 덱의 형태

아래는 `testing/decks/quarterly`의 덱 진입점, 마스터, 실적 슬라이드다. 이 덱은 편의 prop(`slideSize`, `textStyles`,
`placeholder`, `frame`, `bold`, `level`)으로 쓰고, 같은 값을 스키마 prop(`sldSz`, `txStyles`, `nvSpPr.nvPr.ph`,
`spPr.xfrm`, `rPr.b`, `pPr.lvl`)으로도 쓸 수 있다. 덱 테스트가 아래 코드와 덱 파일이 같은지 검사한다.

```tsx
// deck.tsx
import { CustomShow, Presentation, Section } from "@typeslides/components";
import { CorporateMaster } from "./masters/corporate";
import Cover from "./slides/cover";
import Results from "./slides/results";
import Media from "./slides/media";
import Charts from "./slides/charts";
import Plan from "./slides/plan";
import Motion from "./slides/motion";
import Summary from "./slides/summary";

export default (
  <Presentation slideSize={{ width: "33.867cm", height: "19.05cm" }} tags={{ owner: "finance" }}>
    <CorporateMaster />
    <Section name="개요">
      <Cover />
    </Section>
    <Section name="실적">
      <Results />
      <Charts />
      <Media />
      <Plan />
      <Motion />
      <Summary />
    </Section>
    <CustomShow name="요약" slides={["cover", "results"]} />
  </Presentation>
);
```

```tsx
// masters/corporate.tsx
import { Layout, Master, Shape, Theme } from "@typeslides/components";
import { corporateTheme } from "../theme";

export function CorporateMaster() {
  return (
    <Master id="corporate" textStyles={{ title: { levels: [{ size: "40pt", latin: "+mj-lt" }] } }}>
      <Theme {...corporateTheme} />
      <Shape key="title" placeholder={{ type: "title" }}
             frame={{ x: "1.27cm", y: "0.76cm", width: "31.33cm", height: "3.18cm" }} />
      <Shape key="body" placeholder={{ type: "body", idx: 1 }}
             frame={{ x: "1.27cm", y: "4.45cm", width: "31.33cm", height: "12.6cm" }} />
      <Shape key="date" placeholder={{ type: "dt", idx: 10 }}
             frame={{ x: "1.27cm", y: "17.66cm", width: "7.62cm", height: "1.01cm" }} />
      <Shape key="footer" placeholder={{ type: "ftr", idx: 11 }}
             frame={{ x: "11.22cm", y: "17.66cm", width: "11.43cm", height: "1.01cm" }} />
      <Shape key="number" placeholder={{ type: "sldNum", idx: 12 }}
             frame={{ x: "24.98cm", y: "17.66cm", width: "7.62cm", height: "1.01cm" }} />
      <Layout id="title-content" name="제목 및 내용" type="obj">
        <Shape key="title" placeholder={{ type: "title" }} />
        <Shape key="body" placeholder={{ type: "body", idx: 1 }} />
        <Shape key="date" placeholder={{ type: "dt", idx: 10 }} />
        <Shape key="footer" placeholder={{ type: "ftr", idx: 11 }} />
        <Shape key="number" placeholder={{ type: "sldNum", idx: 12 }} />
      </Layout>
    </Master>
  );
}
```

```tsx
// slides/results.tsx
import { Comment, Notes, P, Placeholder, R, Slide, Title } from "@typeslides/components";

export default function Results() {
  return (
    <Slide layout="title-content" key="results">
      <Title>분기 실적</Title>
      <Placeholder key="body" type="body" idx={1} tags={{ source: "erp", quarter: 3 }}>
        <P>매출 <R bold>12%</R> 증가</P>
        <P level={1}>신규 고객 수 증가</P>
      </Placeholder>
      <Comment
        key="check"
        author="김지원"
        initials="JW"
        created="2026-10-01T09:00:00.000"
        pos={{ x: "20cm", y: "5cm" }}
        replies={[{ author: "이도윤", created: "2026-10-01T10:30:00.000", text: "재무팀 확인 완료" }]}
      >
        12%는 잠정치인가요?
      </Comment>
      <Notes>
        <P>전년 대비 수치를 먼저 말한다.</P>
      </Notes>
    </Slide>
  );
}
```

슬라이드 레이아웃 「제목 및 내용」의 개체 틀(placeholder)에는 `frame`(`spPr`의 `xfrm`)이 없으므로 위치를 마스터
개체 틀에서 상속한다. 슬라이드의 `Title`과 `Placeholder`에도 `frame`이 없으므로 슬라이드 레이아웃 개체
틀의 적용 값을 쓰고, 내보낸 PPTX에도 `a:xfrm`을 쓰지 않는다.

## 컴포넌트 이름

모델 타입마다 컴포넌트가 하나 있다. 이름은 아래 순서로 정하고, registry 전체에서 유일하다.

1. 설계가 정한 별칭: `P`(`a:CT_TextParagraph`), `R`, `Br`, `Field`, `Shape`(`p:CT_Shape`), `Group`,
   `Picture`, `Connector`, `GraphicFrame`, `Table`, `TableColumn`, `TableRow`, `TableCell`,
   `ContentPart`
2. 다른 타입이나 예약된 이름과 겹치지 않으면 모델 타입의 Rust 이름(`TextParagraphProperties`)
3. 겹치면 네임스페이스 접두사를 붙인 이름(`c:CT_Title` → `CTitle`). 그래도 겹치면 접두사와 이름 사이에
   밑줄을 넣는다(`m:CT_R` → `M_R`)

구조 컴포넌트(`Presentation`, `Master`, `Layout`, `Slide`, `Notes`, `NotesMaster`, `Theme`, `ThemeOverride`, `Section`, `ExtendedChart`)와
라이브러리 컴포넌트의 이름은 예약되어 모델 타입이 쓰지 않는다.

타이밍, 수식, 차트 그림 영역의 컴포넌트에는 별칭을 두지 않고 2와 3의 규칙으로 정한 이름을 쓴다
(`SlideTiming`, `TLTimeNodeParallel`, `OMath`, `CPlotArea`). `Math`를 모듈에서 가져오면 그 모듈의 JS
전역 객체 `Math`를 가리고, `PlotArea`는 `c:CT_PlotArea`와 `cx:CT_PlotArea`의 두 타입이 겹치기 때문이다.

## props 규칙

- **이름**: 모델 필드 이름을 camelCase로 쓴다(`a:CT_TextParagraphProperties@marL`의 필드 `mar_l` → `marL`). 선택 필드는 선택지마다
  prop이 하나이고 이름은 선택지 이름의 camelCase다(`solidFill`). 선택지 이름이 같은 타입의 필드 이름과
  겹치면 XML 이름에서 만든 이름을 쓴다(`a:CT_HslColor`의 속성 `hue`와 요소 `a:hue` → `hue`와 `aHue`).
  registry는 prop마다 모델 필드와 XSD 행(`a:CT_TextParagraphProperties@marL`)을 기록하고, 생성한
  TypeScript 타입의 문서 주석에 XML 이름을 표시한다.
- **자식 요소 prop**: 객체는 자식 요소 하나를 쓰고, 배열은 반복하고, `true`는 빈 요소를 쓴다
  (`effectLst: true` → `<a:effectLst/>`). 반복되는 필드는 JSX 자식으로도 쓸 수 있다.
- **섞인 선택지 목록**: 반복되는 선택 필드는 필드 이름의 prop으로도 쓸 수 있고, 값은 선택지 하나를 담은
  객체의 배열이다(`choice: [{ set: … }, { animEffect: … }]`). 선택지 prop은 선택지별로 모이므로, 서로 다른
  선택지가 섞인 순서를 지켜야 하는 목록(시간 노드의 동작, 빌드 목록)은 이 형식으로 쓴다.
- **텍스트**: `R`과 `Field`의 자식 텍스트는 `a:t`가 되고, `P`의 자식 텍스트는 앞뒤 자식과의 순서를
  유지한 텍스트 구간이 된다. `Shape`와 `TableCell`의 자식 `P`는 본문(`p:txBody`, `a:txBody`) 하나로 모인다.
  `GraphicFrame`의 자식 `Table`은 그래픽(`a:graphic`)과 표 URI를 단 그래픽 데이터(`a:graphicData`)로, `Table`의
  자식 `TableColumn`은 표 눈금(`a:tblGrid`)으로 모인다. 모이는 필드의 prop을 함께 주면 그 prop이 모인 요소의
  props가 된다(`Shape`의 `txBody`와 자식 `P`가 본문 하나가 된다). 타입은 이렇게 채워지는 필수 필드를 선택
  prop으로 둔다.
- **registry가 채우는 값**: 도형의 `cNvPr`의 `id`는 도형의 키나 요소 경로에서 만들어 다른 도형을 더하거나
  빼도 바뀌지 않고, `name`은 비워 둔다. PPTX를 쓸 때는 이름 없는 요소에 PowerPoint가 주는 기본 이름을 쓴다.
  기본 이름은 요소 종류를 나타내는 낱말과 `id`보다 1 작은 번호로 이루어지고(「직사각형 3」, 「Title 1」,
  PowerPoint 16.114에서 측정), 낱말은 덱이 텍스트에 선언한 언어(`p:defaultTextStyle`의
  `a:defPPr/a:defRPr@lang`, 선언이 없으면 영어)로 쓴다. 텍스트 개체 틀은 「텍스트 개체 틀 3」으로, 슬라이드 노트
  마스터의 본문만 「슬라이드 노트 개체 틀 4」로 쓴다(PowerPoint 16.114에서 측정). 번호는 그 요소의 `id`에서만
  나오므로 요소를 더해도 다른 요소의 이름은 바뀌지 않는다. PPTX를 가져올 때는 요소의 이름이 그 요소의 기본 이름(덱이 선언한 언어나 영어의 낱말과
`id`보다 1 작은 번호)과 같으면 원문에 쓰지 않고 키도 그 이름에서 만들지 않는다. 쓸 때 같은 이름을 다시 주기
때문이다. 다른 이름은 그대로 쓴다. 로케이터는 이름 없는 요소를 패키지에 쓰이는 기본 이름으로 부르고 찾는다.
덱이 선언한 언어가 영어가 아니면 영어 기본 이름은 가져올 때 빠지고, 다시 쓸 때 그 언어의 기본 이름으로 바뀐다. 값을 줄 수 없는 필수 요소는 빈 요소로 쓴다(`p:spPr`,
  `p:nvGrpSpPr`). 작성 모듈의 도형과 그림이 개체 틀이 아니면서 기하를 주지 않으면 사각형(`prstGeom` `rect`)을, 연결선이 기하를 주지 않으면 선(`prstGeom` `line`)을 쓴다. PowerPoint는 기하가 없는 도형과 그림을 그리지 않고 기하가 없는 연결선이 있는 프레젠테이션은 복구를 요청하며, 슬라이드와 레이아웃의 개체 틀은 물려받은 기하를 따른다(`path-validity`). 작성 모듈의 슬라이드 마스터에 있는 개체 틀이 기하를 주지 않으면 사각형을 쓴다. PowerPoint 16.114는 새로 만든 마스터의 개체 틀마다 사각형을 쓰고 레이아웃의 개체 틀에는 쓰지 않으며, 슬라이드 마스터 보기에서는 기하가 정해진 개체 틀에만 윤곽선을 그린다. 미디어 파일을 재생하는 그림, 속성을 자식 요소로 가진 도형, 가져온 모듈의 요소는 읽은 그대로 쓴다. 표준에 없는 프리셋 이름은 PowerPoint가 복구를 요청하므로 `geometry` prop으로 주든 `spPr`의 `prstGeom`으로 주든 `enum-invalid`로 거부한다. registry가 만드는 텍스트 본문(도형과 표 셀의 `P` 자식을 모은 본문, `body` 편의 prop이 만드는 본문, 본문 없는 개체 틀에 주는 빈 본문)은 목록 스타일이 없으면 PowerPoint처럼 빈 `a:lstStyle`을 쓴다. 가져온 덱의 텍스트 본문은 읽은 그대로 쓴다. 마스터의 색 대응(`clrMap`)과 프레젠테이션의 `notesSz`는 원문에 없으면 PowerPoint가 새
  프레젠테이션에 쓰는 값을 쓴다.
- **편의 prop**: registry는 스키마 prop 위에 자주 쓰는 값을 짧게 쓰는 편의 prop을 정의한다. 편의 prop은
  스키마 prop으로 풀리고, 같은 값을 두 이름으로 함께 쓰면 거부한다. 아래 표의 `frame`(`spPr.xfrm`의
  위치와 크기), `placeholder`(`nvSpPr.nvPr.ph`), `geometry`(`spPr.prstGeom` 또는 `spPr.custGeom`),
  `fill`과 `line`(`spPr`의 채우기와 `a:ln`), `R`의 `bold`·`italic`·`size`(`rPr`의 `b`·`i`·`sz`)와
  `fill`·`outline`·`effects`(`rPr`의 채우기, `a:ln`, `a:effectLst`),
  `P`의 `level`(`pPr.lvl`), `Presentation`의 `slideSize`(`sldSz`), `Master`의 `textStyles`(`txStyles`)가
  편의 prop이다. `geometry`의 `adjust`가 프리셋이 받는 조정값의 일부만 주면 나머지는 프리셋의
  기본값으로 채워 표준이 나열한 순서대로 쓰고, 프리셋이 받지 않는 조정값 이름은 거부한다
  ([model.md](model.md) 「도형과 기하」). 사용자 지정 도형은 사용자 지정 도형 요소의 props(`{ custom }`)나
  경로(`{ paths }`)로 쓴다. 경로는 경로 좌표의 너비 · 높이와 `M` · `L` · `Q` · `C` · `Z` 명령이고,
  PowerPoint 16.114가 자유형 도형에 쓰는 형태로 쓴다. 조정값과 핸들 목록은 비어 있고, 명령이 끝나는
  점마다 각도 0인 연결 지점이 있다. 연결 지점의 위치는 점의 좌표를 도형의 너비와 높이에 대한 비율로
  나타내는 가이드 한 쌍(`csX0`과 `csY0`부터)이 정하고, 텍스트 사각형은 도형 전체다. 편의 prop은 그
  타입의 스키마 prop과 이름이 겹치지 않는다.
- **스케치 스타일**: PowerPoint 서식 창의 스케치 스타일(곡선 `curved`, 자유형 `freehand`, 자유 곡선
  `scribble`)은 도형과 그림, 그리고 도형(`p:sp`)으로 쓰이고 `line`을 받는 컴포넌트(`TextBox`, `Placeholder`,
  `Title`, `CenteredTitle`, `Subtitle`, `SlideNumber`, `DateTime`, `Footer`, `BulletList`, `Callout`)의
  `line`에 쓰는 `sketch`로 정한다. 이 컴포넌트들은 도형과 같은 경로로 스케치를 쓴다. PowerPoint 16.114는
  도형과 그림, 텍스트 상자, 기하를 주지 않은 본문 · 가운데 맞춤 제목 · 부제목 · 날짜 · 바닥글 · 슬라이드 번호
  개체 틀, 말풍선 도형에 스케치 스타일을 고를 수 있게 하고, 어느 것에서 고른 스타일이든 도형과 같은 형태로
  저장한다(PowerPoint 16.114에서 측정, `testing/powerpoint-probes/sketched-outlines`의 `sk-picture`,
  `sk-kinds`). 채우기가 없는(`a:noFill`) 텍스트 상자의 경로는 하나이고, 채우기 요소를 쓰지 않은 텍스트 상자는
  다른 도형처럼 채워진 요소로 보아 경로가 둘이다(PowerPoint 16.114에서 측정, `sk-box`). 선 없음인 도형에는
  서식 창에 스케치 스타일 항목이 없어서(PowerPoint 16.114에서 측정, `sk-kinds`), 선을 쓰지 않고 `line`도
  받지 않는 컴포넌트(`KeyMessage`, `NumberBadge`, `SourceNote` 등)에는 스케치가 없다. 스타일만 쓰면 PowerPoint 16.114가 스타일을
  고를 때 쓰는 시드 1219033472를 쓰고, 시드는 `{ style, seed }`로 따로 정한다. 원문에는 스타일과 시드만 있고
  경로는 없어서, 크기가 바뀌면 경로도 그 크기로 다시 만든다. registry는 요소의 기하(`geometry`나 `spPr`의 기하,
  주지 않으면 사각형)를 선의 스케치 확장(`a:ln/a:extLst/a:ext`의 `ask:lineSketchStyleProps`)에 시드 · 스타일과
  함께 저장하고, 요소 자신의 기하에는 저장한 기하로 만든 스케치 경로를 사용자 지정 도형으로 쓴다([model.md](model.md)
  「도형과 기하」). 그림은 `a:noFill`을 쓰지 않으므로 채워진 요소로 경로를 만든다. 크기를 주는 요소는 registry가
  그 크기로 경로를 쓴다. `Box`가 배치하는 요소, 텍스트에 맞춰 크기가 바뀌는 도형, 슬라이드 레이아웃에서 위치와
  크기를 상속하는 개체 틀은 배치가 끝난 뒤 빌드가 최종 크기로 경로를 쓴다. 텍스트에 맞춰 크기가 바뀌는
  도형은 높이를 주어도 registry가 경로를 쓰지 않고, 빌드가 배치에서 맞춘 크기로 한 번만 쓴다. 그래서 글자
  하나를 고칠 때도 빌드는 그 도형의 크기를 맞춘 뒤 경로를 한 번 만든다. 기하를 주지 않은 개체 틀은 슬라이드
  레이아웃이나 마스터에서 상속한 기하로 경로를 만들고, 스케치 확장에는 기하를 저장하지 않는다. PowerPoint
  16.114도 기하를 주지 않은 제목 개체 틀에 곡선을 고르면 상속한 기하(사각형, 마스터의 제목이 타원이면 타원)로
  만든 경로를 쓰고 스케치에는 기하를 저장하지 않는다(PowerPoint 16.114에서 측정, `sk-ph`, `sk-ph-ellipse`).
  PowerPoint 16.114의 서식 창에서는 연결선과 `line` 프리셋 도형의 스케치 스타일 목록이 비활성화된다(PowerPoint
  16.114에서 측정, `sk-ui`). 그래서 연결선과 기하가 `line`인 도형에 쓴 `sketch`는 거부한다. `R`의 `outline`은
  글자 모양을 따르는 윤곽선이라 스케치가 저장하고 바꿀 자기 기하가 없고, 도형 속성 요소(`a:CT_ShapeProperties`,
  `a:CT_ChartShapeProperties`)는 차트 요소의 속성이기도 해서 차트가 그리는 요소에는 자기 기하가 없다. 그래서 이
  둘의 `sketch`도 거부하고, 스케치는 기하와 틀이 있는 도형이나 그림에 쓴다. 노트 페이지, 노트 마스터, 유인물
  마스터와 대체 콘텐츠 안의 요소는 배치를 거치지 않으므로, 이런 곳의 스케치 요소는 높이까지 포함한 틀과 기하를
  주어야 한다.
- **그림 수정**: PowerPoint 서식 창의 그림 수정(선명도 · 밝기 · 대비)과 그림 색(채도 · 온도)은
  `Picture`의 `corrections`로 정한다. `sharpness`는 -100%에서 100%(양수는 선명하게, 음수는 부드럽게),
  `brightness`와 `contrast`는 -100%에서 100%, `saturation`은 0%에서 400%(100%가 원래 값), `temperature`는
  1500에서 11500 켈빈(6500이 원래 값)이다. 범위를 벗어난 값, 단위 없는 비율, 정수가 아닌 켈빈은 진단과 함께
  거부한다. 파일에는 선명도 · 밝기 · 대비 · 채도를 1/1000퍼센트 단위로(20%는 20000), 온도를 켈빈으로 쓴다. `corrections`는 `src`의 그림에서 계산하므로 `src`가 있어야 한다. registry는 `src`를 그림 계층
  (`a14:imgLayer`)으로, 수정 값을 `a14:imgEffect`로 blip의 확장에 쓰고, blip 자신에는 수정한 그림을 쓴다
  ([model.md](model.md) 「그림과 미디어」). 수정한 그림은 `picture`에 적은 덱 파일이고, `picture`가 없으면
  빌드가 `src`에서 계산한다. 계산한 그림의 자산 경로는
  `.corrected/sharpness=<선명도>,brightness=<밝기>,contrast=<대비>,saturation=<채도>,temperature=<온도>/<원본 경로>.png`
  (값은 파일 단위)다. 같은 원본과 값은 언제나 같은 경로가 되고, 덱 폴더를 읽을 때 숨은 항목은 건너뛰므로 이 경로는 덱
  파일과 겹치지 않는다. 모든 값이 원래 값이면 확장 없이 `src`만 쓰고, 이때 `picture`는 거부한다. `picture`가
  `src`와 같은 파일이어도 거부한다. PowerPoint 16.114는 그림 계층과 blip이 한 파트인 그림의 수정 값을 버리기
  때문이다(PowerPoint 16.114(macOS)에서 측정, TypeCORE의 `testing/powerpoint-probes/picture-corrections`에 있는 `pc-reread`).
  가져오기는 PowerPoint가 계산한 그림을 `picture`로 남기므로, 가져온 그림은 다시 계산하지 않고 PowerPoint가
  저장한 그대로 쓴다. 수정한 그림은 저장된 그림 계층에서 계산한다. 이 빌드가 쓴 덱이면 원본 파일이고,
  PowerPoint가 쓴 덱이면 PowerPoint가 남긴 HD Photo 그림 계층(`hdphotoN.wdp`)을 디코딩한 그림이다. 그래서
  가져온 그림의 `picture`를 지우는 편집은 디코딩한 그림 계층에서 다시 계산한다. PowerPoint가 자기 덱의 그림을
  다시 계산한 결과는 디코딩한 그림 계층에 같은 규칙을 적용한 그림과 1단계를 넘게 다른 샘플이 없다
  (PowerPoint 16.114(macOS)에서 측정, `pc-rebake`). 디코딩하지 못하거나 픽셀 예산을 넘는 그림 계층은 설정한 값과
  PowerPoint의 그림을 그대로 보이고, 편집하면 그 이유를 진단으로 알린다. 일부만 투명한 픽셀은 색에 쓰는 알파를 곱해 정수
  단계로 반올림한 뒤 다시 알파로 나눈 값으로 쓴다. 그 곱한 값으로 비교하면 PowerPoint와 같은 범위 안에 든다
  (PowerPoint 16.114(macOS)에서 측정, `pc-alpha`). 선명하게 하기는 알파를 그대로 두고, 주변 픽셀을 알파로 가중한
  흐림에서 색을 멀어지게 한다. 편집기는 `typecore_image::corrections::refusal`로 수정할 수 없는 그림의
  이유(그림을 읽지 못함, 선명도에 쓸 메모리 초과)를 받아 그 설정을 비활성화한다.
- **단위**: 길이, 각도, 비율은 단위가 붙은 문자열이다(`"12pt"`, `"2.5cm"`, `"30deg"`, `"50%"`).
  TypeScript 템플릿 리터럴 타입으로 단위를 강제하고, 변환 규칙은 [model.md](model.md) 「단위」를
  따른다. 작성 계층의 타입은 단위 문자열만 받고, 기본 계층과 보존 계층의 타입은 파일 단위 숫자(EMU,
  100분의 1포인트)도 받는다([agent-authoring.md](agent-authoring.md) 「타입의 검사 범위」).
- **열거값**: XSD 토큰을 그대로 쓴 문자열 리터럴 합집합이다(`geometry="roundRect"`). `Unknown`
  토큰은 타입에 없다.
- **색**: `"#1F4E79"`, 또는 색 변환을 포함한 객체(`{ scheme: "accent1", lumMod: "75%" }`)다.
- **선택지가 있는 값**: XSD 선택은 판별 필드가 하나인 객체로 쓴다. 채우기는 `"none"`,
  `{ solid: color }`, `{ gradient: { stops, angle } }`, `{ pattern: … }`, `{ picture: … }`,
  `"group"` 가운데 하나다.
- **리터럴과 편집**: 리터럴로 쓴 prop은 출처가 있어 화면에서 편집할 수 있다. 계산으로 만든 값은
  편집할 수 없게 잠근다([architecture.md](architecture.md) 「편집」).
- **필수 값**: XSD의 필수 속성과 필수 요소는 필수 prop이다. 화면에서 요소를 추가하면 필수 props를
  기본값으로 채운다.

## 작성 값과 상속

- **상속 가능한 prop은 모두 선택 prop이다.** prop이 없으면 작성 값(authored value)이 없고, 모델은
  `None`을 저장하고, PPTX에는 쓰지 않는다. PowerPoint에서도 그 속성은 상속된다.
- **XSD 기본값을 prop 기본값으로 채우지 않는다.** 채우면 작성 값이 되어 PPTX에 쓰이고, 마스터를
  고쳐도 슬라이드가 따라 바뀌지 않는다.
- **상속을 끊는 값은 명시 값으로 쓴다.** `fill="none"`은 `a:noFill`을 쓰고, prop이 없는 것과 다르다.
- **편집기의 표시**: 속성 패널은 적용 값(effective value)과 그 값을 정한 노드를 함께 표시한다.
  작성 값이 없는 속성은 「슬라이드 레이아웃 『제목 및 내용』에서 상속」처럼 표시하고, 값을 바꾸면
  원문에 prop을 추가한다. 「상속으로 되돌리기」는 원문에서 prop을 삭제한다.
- **개체 틀의 짝**: 슬라이드의 개체 틀은 `placeholder`의 `type`과 `idx`, 담은 내용으로 슬라이드
  레이아웃의 개체 틀과 짝이 되고, 덱 빌더가 짝의 `idx`를 쓴다([component-model.md](component-model.md)
  「슬라이드 레이아웃」). 짝이 없는 개체 틀은 모델 검증이 원문 위치와 함께 보고한다.

## 기본 컴포넌트

### 구조

| 컴포넌트 | 모델 요소 | 작성하는 것 | 상속하는 것 |
| --- | --- | --- | --- |
| `Presentation` | 프레젠테이션 | 슬라이드 크기, 발표자 노트 크기, 기본 텍스트 스타일, 인쇄 설정, 문서 속성, 포함 글꼴, 사용자 지정 XML 자산, 태그. 쇼 설정은 자식 `PresentationProperties`, 보기 설정은 자식 `ViewProperties`가 쓴다 | 없음 |
| `Theme` | 테마 | 색 체계, 글꼴 체계, 서식 체계(채우기, 선, 효과, 배경 채우기 목록) | 없음 |
| `ThemeOverride` | 테마 재정의 | 슬라이드 레이아웃, 슬라이드, 발표자 노트, 차트, 확장 차트가 원래 적용되는 테마 대신 쓰는 색 체계, 글꼴 체계, 서식 체계 | 없음 |
| `Master` | 마스터 | `id`, 색 대응, 텍스트 스타일(제목, 본문, 기타), 배경, 머리글/바닥글 표시, 도형과 개체 틀 | 자식 `Theme` |
| `Layout` | 슬라이드 레이아웃 | `id`, 이름, 형식(`ST_SlideLayoutType`), 일치 이름, 색 대응 재정의, 배경, 마스터 도형 표시, 도형과 개체 틀 | 마스터, 자식 `ThemeOverride` |
| `NotesMaster`, `HandoutMaster` | 발표자 노트 마스터, 유인물 마스터 | 테마, 색 대응, 텍스트 스타일, 머리글/바닥글 표시, 도형과 개체 틀 | 자식 `Theme` |
| `Section` | 섹션 | 이름. 자식이 그 섹션의 슬라이드다 | 없음 |
| `Slide` | 슬라이드 | `layout`(슬라이드 레이아웃 키), 배경, 숨김, 색 대응 재정의, 화면 전환, 도형 | 슬라이드 레이아웃, 자식 `ThemeOverride` |
| `Notes` | 발표자 노트 | 본문 개체 틀의 텍스트, 도형, 색 대응 재정의 | 발표자 노트 마스터, 자식 `ThemeOverride` |
| `CustomShow` | 사용자 지정 쇼 | `name`, `slides`(슬라이드 키 목록) | 없음 |
| `Comment` | 최신 메모(`p188`) | `id`(중괄호로 감싼 GUID), `author`, `initials`, `created`(UTC로 적은 ISO 날짜와 시각), `status`(`active` · `resolved` · `closed`), `pos`(길이), 자식 텍스트 또는 `P`, `replies`(`{ id, author, initials, created, text }` 목록. `created`는 UTC다. 빈 목록도 빈 답글 목록으로 쓴다) | 없음 |
| `LegacyComment` | 레거시 메모(`p:cm`) | `author`, `initials`, `created`(현지 시각), `pos`(1/576인치 단위의 정수), 자식 텍스트 | 없음 |

`Comment`, `LegacyComment`는 `Slide`의 자식이고 `CustomShow`는 `Presentation`의 자식이다. 쓰기
단계는 다음 규칙으로 쓴다.

- 최신 메모는 슬라이드 ID와 슬라이드의 `p14:creationId`로 슬라이드에 고정한다. `p14:creationId`는
  모든 슬라이드에 쓰고, 원문에 없으면 슬라이드 키로 만든다. PowerPoint는 이 값을 공통 슬라이드 데이터의 확장
  목록(`p:cSld/p:extLst`)에 쓰고, 스키마도 그곳에만 선언한다. 가져오기는 SlideGlance 1처럼 슬라이드 자체의 확장
  목록(`p:sld/p:extLst`)에 쓴 값도 같은 값으로 읽고, 쓰기는 PowerPoint의 위치에 한 번만 쓴다. 작성자는 이름으로 구분하며
  `providerId`는 `None`이다. 출력 경로에서는 현재 시각을 읽지 않으므로 작성 시각은 원문에 적는다.
- 메모와 답글의 GUID는 `id`에 적힌 값을 그대로 쓰고, `id`가 없으면 메모 키와 순서로 만든다. 편집기가 답글을
  게시하면 새 GUID를 `id`에 적으므로, 앞선 답글을 지워도 남은 답글의 GUID가 바뀌지 않는다. 중괄호로 감싼 GUID가
  아닌 `id`는 거부한다.
- `status`가 `resolved`인 메모에는 `complete="100000"`을 함께 쓴다. PowerPoint 16.114는 스레드를 확인하면 두 특성을
  쓰고, 「스레드 다시 열기」를 누르면 둘 다 지운다(측정).
- PowerPoint는 레거시 메모가 있는 프레젠테이션을 저장하면, 무엇을 고쳤든 레거시 메모를 모두 최신 메모로 바꿔
  쓰고, `dt`를 현지 시각으로 읽는다(PowerPoint 16.114에서 측정). 쓰기 단계는 원문이 적은 형식대로 쓰고 레거시
  메모를 최신 메모로 바꾸지 않는다.
- 메모와 답글의 본문에는 빈 목록 스타일(`a:lstStyle`)을 쓴다. PowerPoint 16.114는 저장하는 모든 메모와 답글에 이
  요소를 쓴다(측정).
- 작성자는 덱의 작성자 목록(`AuthorList`)에서 이름이 같고, 머리글자를 적었으면 머리글자도 같은 작성자가 하나뿐이면
  그 작성자의 ID를 쓰고, 그렇지 않으면 이름으로 만든 작성자를 더한다. 작성자 목록은 슬라이드보다 먼저 읽으므로 `Presentation`의 자식
  순서와 관계없다.
- 가져오기는 다시 빌드해 같은 메모가 되는 최신 메모를 `Comment`로 출력한다. 조건은 `id`가 중괄호로 감싼 GUID이고,
  작성자가 작성자 목록에서 이름과 머리글자로 하나만 찾아지고, 작성 시각이 있고, `complete`가 해결 여부와 맞고, 슬라이드 고정이 없거나
  그 슬라이드의 고정과 같고, 본문이 빈 본문 속성과 빈 목록 스타일에 문단 편의 속성으로 쓸 수 있는 문단이고, 답글마다
  `id`와 목록의 작성자와 서식 없는 한 문단이 있는 것이다. 나머지 메모는 메모 목록(`P188CommentList`)에 원래
  순서대로 남고, 레거시 메모는 메모 목록(`PCommentList`)에 남는다.
- 사용자 지정 쇼의 슬라이드 항목은 프레젠테이션이 슬라이드를 가리키는 파트 관계를 그대로 쓴다. 같은
  슬라이드에 파트 관계를 하나 더 만들면 PowerPoint가 복구를 요구한다.
- 태그 이름은 PowerPoint가 저장하는 형태인 대문자로 쓴다. 대소문자만 다른 두 이름은 거부한다.
- 작성한 `Notes`의 노트 페이지에는 본문 개체 틀과 함께 슬라이드 이미지 개체 틀과 슬라이드 번호 개체 틀을 쓴다.
  PowerPoint는 모든 노트 페이지에 이 셋을 쓰고, 슬라이드 이미지 개체 틀이 없는 노트 페이지에는 슬라이드를
  그리지 않는다. 작성자가 같은 종류의 개체 틀을 쓰면 작성자의 개체 틀을 쓰고, 가져온 노트 페이지는 읽은 개체 틀만 쓴다.
- 노트를 쓰고 `NotesMaster`를 쓰지 않은 덱은 PowerPoint의 기본 발표자 노트 마스터를 받는다. 머리글, 날짜,
  슬라이드 이미지, 본문, 바닥글, 슬라이드 번호 개체 틀과 12pt 노트 텍스트 스타일이 있고, 테마는 첫 마스터의
  테마다. 기본 노트 페이지(7.5 × 10in)에서 슬라이드 이미지 개체 틀은 위에서 1,143,000EMU, 높이
  3,086,100EMU이고, 너비는 슬라이드의 가로세로 비율을 따르며 페이지 가운데에 놓인다. 슬라이드가 페이지보다
  넓으면 페이지 밖으로 나간다. 다른 상자는 슬라이드와 관계없다(PowerPoint 16.114에서 측정). 노트 페이지
  크기가 기본과 다르면 모든 상자를 페이지의 너비와 높이 비율로 늘이거나 줄인다. 작성한 `NotesMaster`는 쓴
  그대로 쓴다.
- 유인물 마스터 보기와 슬라이드 노트 마스터 보기에서는 마스터가 없는 덱에 PowerPoint가 추가하는 것과 같은
  마스터를 쓴다(`default_page_master`). 개체 틀의 이름과 안내 문구, 날짜는 앱의 언어로 쓰고, 테마는 슬라이드
  마스터의 테마와 관계없이 PowerPoint의 기본 테마다(PowerPoint 16.114에서 측정). 노트가 있는 덱에
  `NotesMaster`를 쓸 때는 노트 페이지의 모양이 바뀌지 않도록 빌드가 만든 마스터의 테마를 그대로 쓴다.

### 프레임 요소

| 컴포넌트 | 모델 요소 | 주요 props |
| --- | --- | --- |
| `Shape` | 도형(`p:sp`) | `frame`, `geometry`(프리셋 토큰과 조정값 또는 사용자 지정 도형), `fill`, `line`, `effects`, `scene3d`, `shape3d`, `style`, `body`(본문 속성), `listStyle`, `placeholder`, `hyperlink`, `textBox`, 자식 문단 |
| `Group` | 그룹(`p:grpSp`) | `frame`, `fill`, `effects`, 자식 도형 |
| `Picture` | 그림(`p:pic`) | `frame`, `src`(그림 자산, 미디어의 포스터 프레임이나 아이콘), `crop`, `corrections`(그림 수정: 밝기 · 대비 · 채도 · 온도와 수정한 그림), `fillMode`, `effects`, `video`(미디어 자산 경로), `audio`(경로 또는 `{ src, duration }`), `placeholder`, `hyperlink`. 미디어의 자막 트랙은 `nvPicPr.nvPr`의 `p14:media` 확장에 두고, 트랙의 `rEmbed`는 WebVTT 파일의 덱 경로, `rLink`는 주소다 |
| `Connector` | 연결선(`p:cxnSp`) | `frame`, `geometry`, `line`, `from`과 `to`(`{ shape, site }`: 같은 파트 도형의 키와 그 연결 지점 번호. `stCxn` · `endCxn`의 `id`로 쓴다), `hyperlink`. `from`과 `to`를 모두 쓰면 `frame`을 생략할 수 있고, 그때는 빌드가 경로를 정한다(「배치와 절대 좌표」의 연결선) |
| `Table`, `TableColumn`, `TableRow`, `TableCell` | 표, 표 열, 표 행, 표 셀 | 표 스타일 ID와 플래그, 열 너비, 행 높이, 셀의 `gridSpan` · `rowSpan` · `hMerge` · `vMerge` · 셀 속성 · 문단 |
| `Chart` | 차트 파트와 그래픽 프레임 | `frame`, 차트 공간 속성, 자식 `CPlotArea`(차트 종류별 그룹과 계열, 축), 범례, 제목, 자식 `ChartStyle`(차트 스타일 파트), `ColorStyle`(차트 색 파트), `CdrDrawing`(차트 위에 그리는 차트 안 도형(`c:userShapes`) 파트). `userShapes` prop은 받지 않는다 |
| `ExtendedChart` | 확장 차트 파트(`cx:chartSpace`)와 그래픽 프레임 | `frame`, `name`, 확장 차트 공간 속성(`chartData`, `chart`), 자식 `ChartStyle`(차트 스타일 파트), `ColorStyle`(차트 색 파트) |
| `SmartArt` | SmartArt 파트(데이터 모델, 레이아웃 정의, 빠른 스타일, 색)와 그래픽 프레임 | `frame`, `name`, `layout`(`list` · `process` · `cycle`), `colors`(`accent1`~`accent6`), `items`(문자열 또는 `{ text, items }`) |
| `OleObject` | OLE 개체 | `frame`, `src`(내장 파일 자산. 통합 문서 · 문서 · 프레젠테이션은 패키지 관계로 연결한다), `progId`, `preview`(미리 보기 그림. PowerPoint는 그림이 없는 개체가 있는 덱을 열 때 복구를 물으므로, 쓰지 않으면 `required-missing`이다). 도형 트리의 자식으로 쓰면 그래픽 프레임에 담겨 `p:embed`와 미리 보기 그림을 담은 `p:oleObj`로 쓰인다. `name`은 `p:oleObj`의 이름이다 |
| `ContentPart` | 콘텐츠 파트(잉크) | `rId`(InkML 파일의 덱 경로), `nvContentPartPr`, `xfrm`(위치와 크기). 자식 `ContentPart`는 `p:contentPart`로 쓰이고, 같은 타입의 `p14:contentPart`는 도형 트리의 `contentPart14` prop으로 쓰인다 |

PowerPoint는 SmartArt를 파일에 든 레이아웃 정의로 배치하고, `uniqueId`가 내장 정의를 가리켜도 내장
정의를 쓰지 않는다. 그래서 TypeSlides는 ECMA-376 Part 1 §21.4의 배치 알고리즘(snake, lin,
cycle, tx, sp)으로 작성한 자체 정의를 파일에 쓴다. 그림 캐시는 `typecore-layout`의 SmartArt 배치
엔진이 이 정의로 만들고(가져온 정의도 같은 엔진이 배치한다. 「SmartArt」, `model.md`), PowerPoint는
정의에서 그림을 다시 만든다. 항목의 하위 항목은
해당 항목 도형 안의 글머리 기호가 된다. 데이터 점의 모델 ID는 SmartArt 키와 항목 경로에서 만들므로
같은 원문은 같은 ID를 낸다.

가려진 표 셀(`hMerge`, `vMerge`)도 `TableCell`이다. 가져온 PPTX의 가려진 셀에 남아 있는 텍스트를
보존하기 위해서다. 작성자가 병합 범위만 쓰면 되도록, 라이브러리의 `DataTable`이 가려진 셀을
계산해 채운다.

### 하이퍼링크

`Shape`, `Picture`, `Connector`, `GraphicFrame`의 `hyperlink`와 `R`의 `href`는 같은 값을 받아 그 요소의
`a:hlinkClick`으로 쓴다. 네 컴포넌트의 `hoverHyperlink`도 같은 값을 받아, 쇼에서 포인터를 요소 위로 옮기면 따라가는
`a:hlinkHover`로 쓴다. 그룹은 링크를 받지 않는다. PowerPoint 16.114도 그룹을 선택하면 「하이퍼링크」를 흐리게
표시한다.

| 값 | 쓰는 `a:hlinkClick`이나 `a:hlinkHover` |
| --- | --- |
| 문자열 또는 `{ to, tooltip }` | `to`가 주소, 덱 파일, `slide:<키>`이면 그 대상을 가리키는 관계를 쓴다. 슬라이드에는 `action="ppaction://hlinksldjump"`를 더한다 |
| `{ jump, tooltip }` | `jump`는 `first` · `last` · `next` · `previous` · `lastViewed` · `end`이고, 빈 `r:id`와 `action="ppaction://hlinkshowjump?jump=firstslide"`(차례로 `lastslide` · `nextslide` · `previousslide` · `lastslideviewed` · `endshow`)로 쓴다 |
| `{ show, back, tooltip }` | `show`는 사용자 지정 쇼의 `p:custShow@id`다. 빈 `r:id`와 `action="ppaction://customshow?id=<show>"`로 쓰고, `back`이면 `&return=true`를 더해, 사용자 지정 쇼가 끝나면 링크가 있던 슬라이드를 다시 표시한다 |
| `{ jump: "none" }` | 아무것도 하지 않는 클릭이다. 빈 `r:id`와 `action="ppaction://noaction"`으로 쓴다. PowerPoint 16.114는 동작을 정하지 않은 실행 단추에 이 링크를 쓴다(측정) |
| `highlight` | 객체로 쓴 모든 링크가 받는다. `true`이면 클릭하는 동안 눌린 모양을 보이는 `highlightClick="1"`을 더하고, `false`(기본값)이면 쓰지 않는다. PowerPoint 16.114는 그리는 실행 단추마다 이 값을 쓴다(측정) |
| `sound` | 객체로 쓴 모든 링크가 받는다. 링크를 따라갈 때 재생할 덱 폴더의 WAV 파일이고, 파일 이름을 `name`으로 붙인 `a:snd`로 쓴다 |
| `stopSound` | 객체로 쓴 모든 링크가 받는다. `true`이면 재생하던 소리를 멈추는 `endSnd="1"`을 더한다. `sound`와 함께 쓸 수 없다 |

덱 파일을 가리키는 링크는 그 파일을 패키지에 넣지 않고, 덱 폴더에서 본 파일 경로를 대상으로 하는 외부 관계(`TargetMode="External"`)로
쓴다. 파일이 덱 폴더에 없어도 링크는 쓴다. PowerPoint 16.114도 파일 링크를 이렇게 쓰고, 다른 폴더에 저장해도 상대 경로를 쓴 그대로
두며 파일을 복사하지 않는다. 링크가 그 파일을 담은 패키지 파트를 가리키면 PowerPoint 16.114는 패키지를 복구하자고 묻는다
(`testing/powerpoint-probes/deck-file-links`). 대상 경로의 공백은 `%20`, `%`는 `%25`, `#`는 `%23`으로 쓰고, 한글과 폴더 사이의 `/`를
비롯한 나머지 문자는 그대로 쓴다. PowerPoint 16.114도 공백을 `%20`으로 쓰고 한글은 그대로 두며, 이스케이프하지 않은 `#`는 파일 안의
위치가 시작되는 곳으로 읽는다(같은 측정). 가져오기는 덱 폴더 안의 상대 경로인 대상의 이스케이프를 풀어 파일 경로로 읽는다.
`tooltip`은 화면 설명이며 `tooltip` 속성으로 쓴다. 원문에 쓴 `CustomShow`의 `id`는 프레젠테이션의 사용자 지정 쇼
가운데 0부터 센 순서이고, 가져온 덱은 읽은 `id`를 그대로 둔다. 덱에 없는 `id`를 가리키는 링크는 `reference-dangling`으로 거부한다.
PowerPoint 16.114는 그런 덱을 연 뒤 저장하지 않아도 복구를 요구한다. 가져오기는 그 링크를 아무것도 하지 않는
클릭(`ppaction://noaction`)으로 바꾸고 가져오기 결과에 알린다. 미디어 그림의 클릭 동작(`ppaction://media`)은 링크가
아니므로 `video` · `audio`와 `hyperlink`를 함께 쓰면 충돌로 거부한다. 가져오기는 이 표가 쓰는 속성만 담은
`a:hlinkClick`을 이 값으로 바꾸고(`highlightClick="1"`은 `highlight`, `ppaction://noaction`은 `jump: "none"`), 다른 속성이 있는 링크는
스키마 속성 그대로 둔다. `highlightClick="0"`처럼 기본값을 적어 둔 링크도 그대로 둔다.

포인터를 올리면 따라가는 링크(`a:hlinkHover`, 글자의 `a:hlinkMouseOver`)가 웹 주소, 파일, 다른 프레젠테이션, 프로그램, 매크로, 개체 동작을
가리키면 뷰어는 누를 때만 연다(viewer.md 「포인터를 올리면 따라가는 링크」). 가져오기는 그런 링크를 바꾸지 않고, 슬라이드마다 종류와 개수를
결과에 알린다.

링크가 가리키는 관계가 파일에 없으면 그 링크가 있는 요소와 글자는 그대로 그리고, 링크는 어디로도 이동하지 않는다. 가져오기 결과에
슬라이드, 슬라이드 레이아웃, 마스터, 발표자 노트, 메모, SmartArt마다 그런 링크의 개수와 첫 관계 ID를 알린다.

### 텍스트

| 컴포넌트 | 모델 요소 | 주요 props |
| --- | --- | --- |
| `P` | 문단 | `level`, 맞춤, 들여쓰기, 줄 간격, 문단 앞뒤 간격, 글머리 기호, 탭, 끝 글자 속성 |
| `R` | 텍스트 구간 | 크기, 굵게, 기울임, 밑줄, 취소선, 글꼴(`latin`, `ea`, `cs`, `sym`), 채우기, 윤곽선, 효과, 강조 표시, 언어, 하이퍼링크 |
| `Br` | 줄바꿈 | 글자 속성 |
| `Field` | 필드 | `type`, 캐시 텍스트, 글자 속성 |
| `OMath`, `OMathPara` | 수식, 수식 문단 | Office 수식 트리. 텍스트 구간 사이의 수식은 `TextMath`(`a14:m`)가 담는다 |

서식 있는 텍스트는 JSX 자식 구간으로 쓴다. `P`의 자식 문자열은 글자 속성이 없는 텍스트 구간이 되고,
서식이 있는 구간은 `R`로 쓴다. 화면에서 일부 글자의 서식을 바꾸면 해당 구간을 `R`로 나누거나 이웃한
`R`과 합치는 원문 패치를 만든다.

### 타이밍

| 컴포넌트 | 모델 요소 |
| --- | --- |
| `SlideTiming` | 슬라이드의 타이밍 컨테이너(`p:timing`). 빌드 목록은 props이고 자식은 시간 노드다 |
| `TLTimeNodeParallel`, `TLTimeNodeSequence`, `TLTimeNodeExclusive` | 시간 노드 컨테이너(`p:par`, `p:seq`, `p:excl`) |
| `TLAnimateBehavior`, `TLAnimateColorBehavior`, `TLAnimateEffectBehavior`, `TLAnimateMotionBehavior`, `TLAnimateRotationBehavior`, `TLAnimateScaleBehavior`, `TLCommandBehavior`, `TLSetBehavior`, `TLMediaNodeAudio`, `TLMediaNodeVideo` | 동작 시간 노드(`p:anim`, `p:animClr`, `p:animEffect`, `p:animMotion`, `p:animRot`, `p:animScale`, `p:cmd`, `p:set`, `p:audio`, `p:video`) |

대상은 도형 키와 텍스트 범위로 쓴다. 시작·끝 조건, 반복, 속도 같은 공통 시간 노드 속성은 각
컴포넌트의 props다.

### 보존

| 컴포넌트 | 모델 요소 | 주요 props |
| --- | --- | --- |
| `Preserved` | 보존 조각 | `src`(덱 폴더 `preserved/` 아래의 보존 파일 경로), `before`(뒤따르던 형제 요소의 이름) |
| `AlternateContent`, `Choice`, `Fallback` | `mc:AlternateContent`와 그 분기 | `Choice`의 `requires`와 `namespaces`(네임스페이스 표에 없는 필요 접두사와 그 URI). 각 분기는 자신이 놓인 요소의 필드를 props와 자식으로 담고, 도형 트리의 분기는 도형을 자식으로 담는다 |
| `Diagram` | 데이터 모델, 레이아웃 정의, 빠른 스타일, 색 정의 파트와 그림 캐시를 그대로 담은 SmartArt | `graphicFrame`, `frame`, `name`. 자식은 데이터 모델 컴포넌트와, 파일에 있는 레이아웃 정의, 빠른 스타일, 색 정의, 그림 캐시(`dsp:drawing`) 컴포넌트다 |

`Preserved`의 파일은 가져오기가 `preserved/manifest.json`에 SHA-256, 원래 파트, 부모 요소의 타입과 함께
기록한 파일만 쓸 수 있다. 목록에 없는 파일, 해시가 다른 파일, 부모 요소의 타입이 prop이나 자식으로 쓰는
요소를 담은 파일은 거부한다. 다만 선언하지 않은 속성이 있는 단순 값 요소는 모델도 보존 조각으로 두므로
`Preserved`로 쓸 수 있다. PowerPoint가 값을 `val` 속성에 쓰는 단순 값 요소(`cx:binSize` · `cx:binCount` ·
`cx:axisId`)는 스키마 대응에 그 속성을 선언하고, 가져오기는 `val` 속성과 텍스트 가운데 어느 형식이든 prop으로
읽으며, 쓰기는 PowerPoint가 여는 유일한 형식인 `<cx:binCount val="5"/>`로 쓴다
(`testing/powerpoint-probes/chartex-simple-forms`). `AlternateContent`는 분기가 채우는 첫 필드 안에서, 그 필드에서
자신보다 앞서 읽은 항목 뒤에 `mc:AlternateContent`로 쓰인다. 슬라이드 같은 파트 자체의 필드를 채우는
분기는 도형 트리에 넣지 않고 그 파트에 쓴다.
같은 타입을 받는 단일 필드가 여럿이면(`m:f`의 `m:num`과 `m:den`) 그 타입의 자식 컴포넌트는, 개수가 prop으로
채우지 않은 필드 수와 같을 때 스키마 순서대로 필드를 채운다. 개수가 다르면 어느 필드인지 정할 수 없으므로
모호하다고 거부한다. 가져오기는 이 규칙으로 다시 읽을 수 있는 형식만 쓴다. 원문 파트에 없는 필드가 있으면
(`m:den`이 없는 `m:f`) 그 필드를 스키마 순서의 위치에 빈 자식 컴포넌트로 쓰고, 원문에 없던 요소를 썼다고 보고한다.

### 프레임 없는 값

부모 안에 한 번만 나오는 값은 prop이다.

| 값 | 쓰는 곳 |
| --- | --- |
| 화면 전환 | `Slide`, `Layout`, `Master`의 `transition`. 확장 전환(`p14` 전환, `p15:prstTrans`, `p159:morph`)과 `p14:dur`가 있는 전환은 PowerPoint가 저장하는 `mc:AlternateContent`로 쓰고, 작성한 `AlternateContent`는 작성한 그대로 쓴다(「화면 전환의 대체 전환」) |
| 머리글/바닥글 표시 | `Master`, `NotesMaster`, `HandoutMaster`의 `headerFooter` |
| 문서 속성 | `Presentation`의 props |
| 쇼 설정, 보기 설정 | `Presentation`의 자식 `PresentationProperties`(`showPr`), `ViewProperties` |
| 개요 보기의 슬라이드 목록 | `ViewProperties`의 `outlineViewPr.sldLst.sld`. 항목마다 슬라이드는 `rId: "slide:<키>"`로, 제목만 보이게 접었는지는 `collapse`로 쓴다 |
| 게시한 웹 페이지 | `PresentationProperties`의 `htmlPubPr`. `rId`는 페이지의 주소다 |
| 읽기 전용 권장(「항상 읽기 전용으로 열기」) | `PresentationProperties`의 `extLst`: URI `{1BD7E111-0CB8-44D6-8891-C1BB2F81B7CC}`인 확장의 `readonlyRecommended: { val: true }` |
| 태그 | `Presentation`, `Master`, `Layout`, `Slide`와 도형 컴포넌트의 `tags`. `{ 이름: 값 }`은 이름 순서로 쓰고, `[[이름, 값], ...]`은 적은 순서로 쓴다. PowerPoint는 태그 순서를 태그 번호로 유지하므로, 가져오기는 이름 순서가 아닌 태그 목록을 배열로 적는다 |

## 라이브러리 컴포넌트

라이브러리 컴포넌트는 `packages/library`의 계약과 디자인으로 선언하고, registry가 그 선언에서 생성한 항목(이름, props, 받는 자식,
디자인)과 Rust 전개 함수로 정의한다. 완전성 검사의 대상이 아니다. 아래 표의 전개는 각 컴포넌트의 첫 디자인(내장 디자인)이고,
`TakeawayBand` · `QuoteBlock` · `NumberedBadge`는 `KeyMessage` · `Quote` · `NumberBadge`의 디자인을 고정한 별칭 태그다
([component-model.md](component-model.md) 「원문 형식」). JSX 런타임은 라이브러리 컴포넌트를 등록된 요소로 내보내고, registry가 빌드 중에 기본 컴포넌트
트리로 전개한다. `@typeslides/components`에는 타입 선언과 JSX 런타임이 있고 라이브러리 컴포넌트의 JS 구현은 없다. 전개 함수와 잔여 props의
병합은 [agent-authoring.md](agent-authoring.md) 「컴포넌트 계층과 진입점」이 정한다.

| 라이브러리 컴포넌트 | 풀린 결과 |
| --- | --- |
| `Title`, `Subtitle`, `Placeholder` | `placeholder` prop이 있는 `Shape` |
| `Footer`, `SlideNumber`, `DateTime` | 바닥글(`idx` 11), 슬라이드 번호(`idx` 12, `slidenum` 필드), 날짜(`idx` 10, `format`의 날짜 필드) 개체 틀 |
| `BulletList` | `items`(문자열 또는 `{ text, items }`)의 단계별 `P`. 단계마다 글머리 기호를 텍스트 왼쪽 0.25인치에 둔다 |
| `DataTable` | `columns`(열 너비)와 `rows`(텍스트 또는 `{ text, colSpan, rowSpan, fill, border }`)의 표. 셀의 `fill`은 셀 채우기를, `border`는 셀의 네 테두리(`lnL`, `lnR`, `lnT`, `lnB`)를 같은 선으로 쓴다. 병합 범위에서 가려진 셀을 계산하고, 행과 열 ID는 PowerPoint가 새 표에 매기는 값(행 10000부터, 열 20000부터)으로 쓴다 |
| `BarChart`, `LineChart`, `PieChart`, `AreaChart`, `ScatterChart`, `RadarChart` | `Chart`와 차트 종류 그룹, 계열, 축, 범례. `graphicFrame` 설정(계약 버전 3)은 차트를 보여 주는 그래픽 프레임의 스키마 props로 `Chart`의 `graphicFrame`에 그대로 넘긴다 |
| `Animate`와 효과 컴포넌트(「효과 컴포넌트」) | 슬라이드의 `SlideTiming`. 효과마다 PowerPoint가 쓰는 시간 노드를 쓴다 |
| `KpiTile` | 라벨, 큰 수치, 증감을 세로로 쌓은 `Box`와 텍스트 `Shape` |
| `TakeawayBand` | 채운 사각형 `Shape` 하나와 그 안의 요약 문장 |
| `QuoteBlock` | 인용문 `Shape`와 출처 `Shape`를 쌓은 `Box` |
| `NumberedBadge` | 번호 텍스트를 담은 `ellipse` 프리셋 `Shape` |
| `Callout` | 말풍선 프리셋 `Shape`와 그 텍스트. 꼬리는 `tailSide`(`top` · `right` · `bottom` · `left`)와 `tailOffset`(그 변을 따라간 비율)으로 받고, 전개가 프리셋 조정값으로 바꾼다 |
| `Swatch` | 색을 채운 사각형 `Shape`와 색 이름 · 16진 값 텍스트를 쌓은 `Box` |
| `SourceNote` | 출처 문구를 담은 텍스트 `Shape` |
| 관계 도식 컴포넌트(「관계 도식 컴포넌트」) | `Box`, 프리셋 도형 `Shape`, 키로 연결한 `Connector` |

프리셋 효과 표는 PowerPoint 측정으로 만든 표이며, 라이브러리 컴포넌트와 쓰기 단계가 같은 표를 쓴다.

미디어 그림은 PowerPoint가 삽입하는 형태로 쓴다. 파일은 `a:videoFile` · `a:audioFile`로 연결하고
`p14:media`로 포함하며, 그림을 클릭하면 재생되도록 `ppaction://media` 동작을 둔다. 슬라이드 타이밍에는
도형 순서대로 미디어마다 클릭 시퀀스와 미디어 노드(`p:video` · `p:audio`, 음량 80%)를 슬라이드의 효과
다음에 registry가 더한다. 동영상의 클릭 시퀀스는 재생과 일시 정지를 전환한다. 오디오의 클릭 시퀀스는
처음부터 파일 길이만큼 재생하므로 `audio`에 `duration`(초)이 있을 때만 쓰고, 없으면 미디어 노드만
쓴다. 미디어 그림과 타이밍, `DataTable`의 표는 PowerPoint가 같은 덱을 다시 저장한 결과와 도형 이름을
제외하고 같다.

### 효과 컴포넌트

`Animate`는 `Slide`의 자식이고, 자식 효과를 적힌 순서대로 재생한다. 효과는 `target`(도형 키),
`start`(`onClick` · `withPrevious` · `afterPrevious`), `duration`과 `delay`(초)를 받는다. 첫 효과가 이전 효과와 함께나 다음에 시작하면 슬라이드와 함께 시작하고(PowerPoint 16.114 측정: 첫 단계의 시작 조건에 `onBegin`이 주 시퀀스를 가리킨다), 그 밖의 첫 효과는 클릭으로 시작한다. 시간 노드 구조와 번호는
`testing/powerpoint-probes/effects`의 측정을 따르고, 덱 테스트는 모든 효과를 쓴 슬라이드의 타이밍이
PowerPoint가 같은 슬라이드를 저장한 결과와 같은지 비교한다.

효과 컴포넌트는 종류마다 다음과 같다. 자기 속성이 있는 컴포넌트는 도형이 바뀌는 값을 그 속성으로 받는다.

| 종류 | 컴포넌트 | 자기 속성 | 값을 쓰는 시간 노드 |
| --- | --- | --- | --- |
| 나타내기 | `Appear`, `Fade`, `Zoom`, `Split`, `FloatIn` | | |
| 나타내기 | `FlyIn`, `Wipe` | `from`: 들어오는 방향(`top` · `right` · `bottom` · `left`). 기본값 `bottom` | 프리셋 옵션(`presetSubtype`)과 그 방향의 동작 |
| 강조 | `FillColor` · `LineColor` · `FontColor` | `color`: 바뀐 뒤의 색. 기본값 강조 2 | `p:animClr`(`fillcolor` · `stroke.color` · `style.color`) |
| 강조 | `GrowShrink` | `size`: 도형 크기에 대한 비율. 하나(`"150%"`)이면 너비와 높이에 함께 쓰고, `{ width, height }`이면 따로 쓴다. `[{ at, size }]`는 한 번 재생하는 동안의 시점마다 크기를 정한다. 기본값 `150%` | `p:animScale`. 시점이 있으면 너비와 높이의 `p:anim`(`ppt_w` · `ppt_h`) 키프레임 |
| 강조 | `Spin` | `by`: 시계 방향 각도. 음수이면 반대 방향. 기본값 `360deg` | `p:animRot` |
| 강조 | `Transparency` | `amount`: 투명한 정도. 기본값 `50%`. `duration`이 없으면 슬라이드가 끝날 때까지 이어진다 | `p:set`(`style.opacity`)과 `image` 필터의 `p:animEffect` |
| 끝내기 | `FadeOut` | | |
| 이동 경로 | `MotionPath` | `path`: 도형이 있는 곳에서 시작하는 경로. `M` · `L` · `C` · `Z` 명령과, 열린 경로의 끝 `E`로 쓰고, 점은 슬라이드 너비와 높이에 대한 비율이다. 기본값은 슬라이드 높이의 4분의 1만큼 아래로 가는 직선 | `p:animMotion` |

`MotionPath`의 `preset`과 `marks`는 가져온 경로를 원래대로 쓰기 위한 값이다. `preset`은 PowerPoint가 경로 종류에 매긴 번호이고,
`marks`는 경로의 점을 편집할 때 PowerPoint가 쓰는 값(`ptsTypes` · `rAng` · `rCtr`)이다. 직접 쓴 `path`의 번호는 0이고, 경로의
점을 바꾸는 편집은 `marks`를 지운다. 점마다 지나는 시점은 정할 수 없다. `p:animMotion`에 그 값이 없다.

텍스트에 재생하는 효과는 `build`로 재생 단위를 받는다. `FillColor`와 `LineColor`는 도형의 채우기와 선을 바꾸므로
받지 않는다.

| `build` | 재생 단위 | 시간 노드 |
| --- | --- | --- |
| `object`(기본값) | 도형 전체를 한 번에 재생한다 | 효과 하나 |
| `paragraph` | 배경(채우기, 선 또는 도형 스타일이 있을 때)을 먼저, 그다음 문단을 차례로 재생한다. 첫 수준 문단이 단위이고, 더 깊은 문단은 바로 앞 단위와 함께 재생한다 | 배경(`p:bg`)과 문단(`p:pRg`)마다 효과 하나. 빈 문단은 건너뛴다 |
| `word` · `letter` | 단어나 글자를 차례로 재생한다 | 효과 하나와 `p:iterate`(`wd` · `lt`) |

`gap`은 한 단위가 시작하고 다음 단위가 시작할 때까지의 간격이다. 초나 `duration`에 대한 비율로 쓴다. 단어와 글자는 `gap`이
없으면 길이의 10%(길이가 0이면 0.5초) 간격으로 재생한다. 문단은 `gap`이 없으면 단위마다 `start`대로 시작하고, `gap`이 있으면
첫 단위만 `start`대로 시작하고 나머지는 이전 효과와 함께 `gap`만큼 늦게 시작한다. `gap={0}`이면 모든 단위를 한 번에
재생한다. 문단과 단어의 수는 대상 도형의 텍스트에서 읽으므로, 텍스트가 바뀌면 같은 슬라이드를 다시 빌드할 때 효과도
바뀐다. 단어는 프레젠테이션의 텍스트 언어로 나눈다. 텍스트가 없는 도형에 쓴 `paragraph`는 진단으로 보고한다.

모든 효과는 재생 방식도 속성으로 받아 효과의 시간 노드(`p:cTn`)에 쓴다.

| 속성 | 값 | 시간 노드 |
| --- | --- | --- |
| `repeat` | 재생 횟수, `untilNextClick`(다음 클릭까지), `untilSlideEnd`(슬라이드 끝까지) | `repeatCount`. 횟수에는 1000을 곱하고, 두 문자열 값은 `indefinite`로 쓴다. `untilNextClick`은 끝 조건(`onNext`)도 쓴다 |
| `autoReverse` | 한 번 재생할 때마다 이어서 거꾸로 재생할지 여부 | `autoRev` |
| `rewind` | 재생이 끝나면 대상을 효과 전 상태로 되돌릴지 여부 | 되돌리면 `fill="remove"`, 아니면 `fill="hold"` |
| `accel` · `decel` | 한 번 재생하는 길이에서 빨라지는 구간과 느려지는 구간의 비율. 합은 100% 이하 | `accel` · `decel` |
| `speed` | 재생 속도의 비율 | `spd` |
| `trigger` | 클릭하면 효과를 시작하는 도형의 키, 또는 효과를 시작하는 책갈피 `{ media, bookmark }`(소리나 비디오의 키와 책갈피의 이름). 슬라이드에 그 키의 소리나 비디오가 없거나 그 이름의 책갈피가 없으면 `reference-dangling` 진단이고, 그 효과는 타이밍에 쓰지 않는다 | 도형의 클릭(`onClick`, `p:spTgt`)이나 책갈피(`onMediaBookmark`, `p14:bmkTgt`)로 시작하는 트리거 시퀀스에 효과를 쓴다 |

`trigger`가 있는 효과는 주 시퀀스가 아니라 그 트리거의 시퀀스(`nodeType="interactiveSeq"`)에서
재생한다. 트리거 시퀀스는 도형마다, 책갈피마다 하나이고, 효과가 처음 적힌 차례대로 주 시퀀스 다음에 쓴다.
`withPrevious`와 `afterPrevious`의 이전 효과는 같은 시퀀스에서 바로 앞에 적힌 효과다.
책갈피의 트리거 시퀀스가 있는 타이밍은 PowerPoint와 같이 `mc:AlternateContent`로 쓴다. `mc:Choice`(`Requires="p14"`)에는
타이밍 전체를 쓰고, `mc:Fallback`에는 책갈피의 시퀀스와 그 효과의 빌드를 뺀 타이밍을 시간 노드의 번호를 바꾸지 않고
쓴다(PowerPoint 16.114 측정). 가져올 때 이 형태는 `mc:Choice`의 타이밍으로 읽고, `mc:Fallback`이 다르면 `AlternateContent`로 둔다.

슬라이드에서 도형이 없어지는 편집(「삭제」, 「잉크 삭제」, 도형의 글을 패턴으로 옮기는 「패턴 적용」)은 그 도형의
키를 쓰던 곳도 함께 고친다. 없는 키가 남으면 `reference-dangling` 오류로 프레젠테이션을 빌드할 수 없다. 규칙은
`typeslides_registry::shape_names` 한곳에 있고, 모든 편집이 이 규칙을 쓴다.

| 도형의 키를 쓰던 곳 | 도형이 없어진 뒤 |
| --- | --- |
| 효과의 `target`, `Kept`에 담긴 시간 노드의 대상 | 효과를 뺀다. 남은 효과가 없으면 `Animate`도 뺀다(PowerPoint 16.114 측정) |
| 효과의 `trigger`(도형의 클릭, 소리나 비디오의 책갈피) | `trigger`를 빼고, 효과를 주 시퀀스의 마지막 효과 뒤로 옮긴다. 시작 방식은 그대로다(PowerPoint 16.114 측정) |
| `Connector`의 `from`과 `to` | 그 끝의 연결을 뺀다. 연결선의 위치와 크기는 그대로다(PowerPoint 16.114 측정) |
| 가져온 그대로 둔 `timing` | 시간 노드에 효과와 같은 규칙을 적용한다. 클릭으로 시작하던 첫 효과가 빠진 단계는 다음 효과의 시작 방식을 따라 앞 단계에 합치고, 앞 단계가 없으면 슬라이드와 함께 시작한다(PowerPoint 16.114 측정) |
| 녹화 이벤트(`showEvtLst`, `Narration`의 `events`) | 그 도형의 이벤트를 뺀다. 이벤트도 도형을 키로 가리키기 때문이다 |

`afterPrevious` 효과는 앞 시작 묶음이 끝나는 시점에 시작하는 새 시작 묶음을 연다. 시작 묶음은 가장 늦게
끝나는 효과와 함께 끝난다. 효과가 끝나는 시점은 `지연 + 한 번 재생하는 길이 × 재생 횟수`이고,
`autoReverse`이면 길이를 두 배로 계산한다. 단어나 글자를 차례로 재생하면 마지막 단위가 시작할 때까지의 시간을
더한다. PowerPoint와 같이 `speed`와 반복하는 총 길이(`repeatDur`)는
계산에 넣지 않고, 끝없이 반복하는 효과(`untilNextClick` · `untilSlideEnd`)는 한 번 재생하는 효과로,
한 번 재생하는 길이에 끝이 없는 효과는 길이 0으로 계산한다(PowerPoint 16.114 측정,
`testing/powerpoint-probes/effect-options`).

빌드 목록과 효과의 빌드 그룹(`grpId`)은 대상 도형의 종류에 따라 registry가 채운다. 텍스트가 있는 도형은
`p:bldP`(채우기, 선 또는 도형 스타일이 있으면 `animBg`)를 받고, 그래픽 프레임은 `p:bldGraphic`을 받는다.
텍스트가 없는 도형, 그림, 그룹은 빌드 목록에 넣지 않는다. `FillColor`와 `LineColor`는 빌드 그룹도 빌드 목록도 받지 않는다.
문단별로 재생하는 효과의 `p:bldP`에는 `build="p"`를, 모든 단위를 한 번에 재생하면 `build="allAtOnce"`를 쓴다.

`Animate`는 효과 컴포넌트와 함께 `Kept`를 자식으로 받는다. `Kept`는 가져온 프레젠테이션의 효과 가운데
효과 컴포넌트로 쓸 수 없는 효과 하나를 담는다. `effect`는 그 효과의 시간 노드(`p:par`)를 스키마 속성으로
담고, `start`는 효과 컴포넌트와 같은 값으로 시작 방식을, `trigger`는 효과를 시작하는 도형의 키나 책갈피를 담는다.
시간 노드의 번호(`id`), 시작 방식(`nodeType`), 빌드 그룹(`grpId`)은 담지 않는다. 쓰기 단계가 효과
컴포넌트와 같은 규칙으로 정하기 때문이다. 쓰기 단계는 `Kept`를 적힌 차례대로 클릭 단계와 시작 묶음에
넣고, 담긴 시간 노드는 번호와 시작 방식만 정해 그대로 쓴다. 지연과 재생 시간은 담긴 시간 노드의 값이고,
시작 묶음이 끝나는 시점도 그 값으로 정한다. 편집 명령은 `Kept`의 차례, `start`, `trigger`만 바꾼다. 종류, 방향, 재생 시간을 바꾸는 명령은
보존된 효과라는 이유로 거부한다.

`Animate`의 `groupKinds`는 가져온 타이밍을 원래대로 쓰기 위한 값이다. PowerPoint는 이진 형식(`.ppt`)에서 연 프레젠테이션을 저장할 때
클릭 단계와 시작 묶음의 시간 노드에 종류(`nodeType`)를 쓴다. 단계는 `clickPar`이고, 묶음은 첫 효과가 `afterPrevious`이면 `afterGroup`,
아니면 `withGroup`이다(PowerPoint 16.114 측정, `testing/powerpoint-probes/binary-ppt`). `groupKinds`가 참이면 모든 단계와 묶음에 이 종류를
쓰고, 없으면 쓰지 않는다. 재생은 어느 쪽이나 같다. 편집 명령은 `groupKinds`를 바꾸지 않는다.

가져오기(R9)는 슬라이드 타이밍의 주 시퀀스와 트리거 시퀀스를 효과 하나씩 읽는다. 효과 컴포넌트로 읽히는
효과는 효과 컴포넌트가 되고, 읽히지 않는 효과는 `Kept`가 된다. 다른 시간 노드를 번호로 가리키는 효과(`tn`)가 있으면
그 슬라이드의 타이밍은 `timing` 속성으로 남는다. 어느 경우든 `Animate`가 쓴 타이밍이 원래 타이밍과 같을
때만 바꾼다. `timing` 속성으로 쓴 슬라이드도 그대로 읽는다.

### 화면 전환의 대체 전환

화면 전환은 PowerPoint for macOS가 저장하는 형태로 쓴다(`testing/powerpoint-probes/transitions`의
「Fallbacks」). 쓰기 단계는 다음 순서로 `transition` 값을 쓴다.

1. `p14:dur`가 있으면 `spd`를 길이에서 정한다. 500ms 이하는 `fast`, 750ms 이하는 `med`, 그보다 길면
   `slow`이고, 길이가 그 속도의 길이(500, 750, 1000ms)와 같으면 `p14:dur`를 쓰지 않는다. 기본값인
   `spd="fast"`는 쓰지 않는다.
2. 왼쪽이나 오른쪽으로 움직이는 확장 전환(`p14:switch`, `p14:flip`, `p14:ferris`, `p14:gallery`, `p14:conveyor`)에 `dir`이
   없으면 재생이 그리는 방향을 쓴다. `switch`와 `flip`은 `r`이고 나머지는 `l`이다. PowerPoint 16.114는 이 다섯 전환에 `dir`이 없는
   파일을 열 때 복구를 요청한다. 다른 `p14` 전환은 속성이 없어도 연다.
3. 확장 전환은 `mc:AlternateContent`로 쓴다. `mc:Choice`는 확장 전환의 네임스페이스(`p14`, `p15`,
   `p159`)를 요구하고 전환을 담는다. `mc:Fallback`은 같은 전환에서 확장 전환을 `p:fade`로 바꾸고
   `p14:dur`를 뺀 전환을 담는다. `spd`, `advClick`, `advTm`, `p:sndAc`는 대체 전환에도 그대로 쓴다.
4. 표준 전환에 `p14:dur`가 남으면 `p14`를 요구하는 `mc:Choice`에 전환을 쓰고, `mc:Fallback`에
   `p14:dur`를 뺀 같은 전환을 쓴다. `p14:dur`가 없는 표준 전환은 `p:transition`에 그대로 쓴다.

`p15:prstTrans`는 PowerPoint가 유지하는 프리셋 12개(`fallOver`, `drape`, `curtains`, `wind`,
`prestige`, `fracture`, `crush`, `peelOff`, `pageCurlDouble`, `pageCurlSingle`, `airplane`,
`origami`) 중 하나를 `prst`로 써야 한다. `prst`가 없으면 PowerPoint가 덱 복구를 요청하고, 다른 값이면
PowerPoint가 전환을 `p:fade`로 바꿔 저장하므로 쓰기 단계는 둘 다 `value-invalid`로 거부한다. 작성 계층의
`prst` 타입은 이 12개만 받고, 기본 계층의 `PresetTransition`은 파일에서 읽은 값을 담도록 문자열을
받는다([agent-authoring.md](agent-authoring.md) 「타입의 검사 범위」).
종류, `advClick`, `advTm`, `p:sndAc` 없이 `spd`와 `p14:dur="2000"`만 있는 전환은 PowerPoint가 전환 없음으로
저장하므로(2000ms는 PowerPoint의 「없음」 전환 길이다) 쓰기 단계가 `value-invalid`로 거부한다.

읽기 단계는 쓰기 단계가 만드는 형태와 정확히 같고 쓰기 단계가 거부하지 않는 `mc:AlternateContent`를
`transition` 값 하나로 읽는다. 이 형태로 저장된 덱과 대체 전환 없이 쓴 덱은 같은 값이 된다. 다른 대체 전환을 담은 대체
콘텐츠는 `AlternateContent`로 읽고 그대로 쓴다.

### 모핑 짝

모핑 짝(morph pair)은 이웃한 두 슬라이드에서 같은 도형으로 이어 그릴 도형의 짝이다. PowerPoint는 모핑
화면 전환이 있는 슬라이드와 그 앞 슬라이드에서 이름이 `!!`로 시작하고 같은 도형을 짝으로 삼는다. 도형
컴포넌트의 `morph` prop은 그 이름을 쓴다. `morph="revenue"`는 `cNvPr/@name`에 `!!revenue`를 쓰고, 같은
값을 쓴 앞 슬라이드의 도형과 짝이 된다. 모핑 화면 전환은 `Slide`의
`transition={{ morph: { option: "byObject" } }}`로 쓴다(`option`은 `byObject` · `byWord` · `byChar` 중 하나이고
반드시 쓴다). `morph`와 `name`은 같은 필드를 쓰므로 함께 쓰면
`prop-conflict`다. 모핑 화면 전환이 있는 슬라이드의 `morph` 값이 앞 슬라이드에 없거나, `morph`를 쓴 도형이
어느 모핑 화면 전환에도 참여하지 않으면 `morph-unpaired`를 보고한다. 가져온 덱의 `!!` 이름은 `name`으로
남는다([import-restructuring.md](import-restructuring.md) 「원칙」).

### 관계 도식 컴포넌트

관계 도식 컴포넌트(relationship diagram component)는 내용 단위 사이의 관계를 도형으로 나타내는
라이브러리 컴포넌트다. 계약의 `relations`는 계획 파일의 관계 목록(순서, 연결, 상하, 소속, 대비, 겹침)에서 고르고, 아래 표의 전개는
각 컴포넌트의 첫 디자인이다. `ChevronSteps`와 `TaperedStack`은 `ProcessSteps`와 `Pyramid`의 디자인을 고정한 별칭 태그다. props는 내용 단위와 그 관계이고 좌표를 받지 않는다. 전개 함수는 props와 호출이
놓인 슬라이드의 팔레트만 읽는 순수 함수이므로 최종 크기를 알지 못한다. 그래서 등록 규칙(registration rule), 곧 도형의 이음매와 연결 지점이 맞는다는 규칙은 전개가
고정하는 값으로 보장한다. 크기에 따라 정해지는 값은 그 크기를 필수 prop으로 받아 전개가 계산하고, 연결은
연결선의 `from` · `to` 키로 쓴다. 키로 쓴 연결선은 `stCxn` · `endCxn`으로 도형의 연결 지점에 붙으므로
PowerPoint에서 도형을 옮겨도 붙은 채로 남고, 키가 범위 밖이면 `reference-dangling`이다.

| 컴포넌트 | 관계 | 전개 결과 | 전개가 보장하는 것 |
| --- | --- | --- | --- |
| `ChevronSteps` | 순서 | `Box` 행, 첫 단계는 `homePlate`, 나머지는 `chevron` 프리셋 `Shape` | 필수 prop `stepHeight`와 단계의 최소 너비를 그 높이로 고정해 짧은 변이 높이가 되게 하고, 조정값으로 홈 깊이를 계산해 둘째 단계부터 그만큼 음수 `marginLeft`를 준다. 앞 단계의 끝이 다음 단계의 홈에 들어간다 |
| `Cycle` | 닫힌 순서 | 절대 배치한 `Box` 안의 노드 `Shape`와 노드 사이의 곡선 `Connector` | 필수 prop `diameter`와 노드 수로 노드 위치를 계산하고, 마지막 노드에서 첫 노드로 잇는 연결선을 쓴다 |
| `Hierarchy` | 상하 | 단계마다 한 행인 `Box` 열과 꺾인 `Connector` | 부모에서 자식마다 연결선을 쓰고, 같은 부모의 자식은 한 행에서 같은 간격으로 놓인다 |
| `Lanes` | 소속과 순서 | 레인(lane, 담당이나 범주별 가로 띠)마다 한 행이고 첫 열이 레인 이름인 `Box` 그리드 | 항목은 (레인, 단계) props로 칸에 놓이고, 레인의 높이는 그리드 트랙이 같게 정한다 |
| `Venn` | 겹침 | 절대 배치한 `Box` 안의 `ellipse` `Shape` | 필수 prop `size`와 `overlap` 비율로 원의 위치를 계산하고, 겹친 영역의 라벨은 그 영역의 중심에 둔다 |
| `Quadrant` | 두 축의 대비 | 2×2 `Box` 그리드와 축 라벨 | 칸은 모두 `1fr` 트랙으로 같은 크기다 |
| `TaperedStack` | 대비의 순위 | 사다리꼴(`trapezoid`) `Shape`를 쌓은 `Box` 열 | 층의 너비를 한 감소량으로 줄이고 조정값을 그 감소량에서 계산하므로, 층의 옆선이 한 직선을 이룬다 |
| `HubSpoke` | 연결 | 절대 배치한 `Box` 안의 중심 `Shape`, 주변 `Shape`, `Connector` | 필수 prop `radius`와 주변 항목 수로 주변 위치를 계산하고, 중심에서 주변마다 연결선을 쓴다 |

`color` prop이 없으면 도형마다 텍스트 색을 그 도형의 채우기에서 정한다. 팔레트의 `bg1`과 `tx1` 가운데
채우기가 보이는 색과 WCAG 2 대비율이 더 큰 쪽을 쓰고, 대비율은 리뷰의 `contrast-low`가 읽는 것과 같은
`Rgb::contrast_ratio`다. 채우기가 투명하면 `bg1` 위에 섞은 색과 비교한다. 채우기를 `"#RRGGBB"`,
`{ scheme }`, `{ rgb }`에 `alpha` · `lumMod` · `lumOff` · `tint` · `shade`를 퍼센트로 붙인 색으로 쓰지
않았거나 읽을 팔레트가 없으면 `bg1`을 쓴다. 팔레트(palette)는 호출이 놓인 슬라이드에 적용되는 테마 색과
색 대응이다. 둘 다 슬라이드가 재정의한 것, 슬라이드 레이아웃이 재정의한 것, 마스터의 것 순서로 찾는다
([model.md](model.md) 「상속: 작성 값과 적용 값」). `color`를 쓰면 단위 도형은 모두 그 색을 쓴다. 레인
머리글과 축 라벨은 채우기가 배경색이거나 없으므로 `tx1`로 고정하고, 겹친 영역의 라벨은 `color`가 없으면
`tx1`을 쓴다.

항목 수가 같아도 크기가 같아야 하는 관계가 아니면, 항목 크기는 내용의 측정으로 정해지고 컴포넌트가
같은 크기를 강제하지 않는다. 등록 규칙은 생성한 입력으로 배치한 모델에서 성질 시험이 확인한다
([agent-authoring.md](agent-authoring.md) 「기계 검사」).

## 배치와 절대 좌표

배치 컴포넌트 `Box`와 슬라이드 루트의 배치 props(페이지 그리드)는 PPTX에 대응하는 요소가 없다.
배치는 자식의 위치와 크기를 계산해 모델에 절대 좌표로 기록한다. 배치 기능의 범위는
[architecture.md](architecture.md) 「배치」에 있다.

props 이름은 taffy `Style` 필드에 대응하는 CSS 속성 이름을 camelCase로 쓰고, 값은 CSS 문법으로 쓴다.
길이는 작성 단위로 쓴다([model.md](model.md) 「단위」).

| 받는 요소 | props(대응하는 taffy `Style` 필드) |
| --- | --- |
| `Box`와 슬라이드 루트 | `display`, `flexDirection`, `flexWrap`, `flexLineCount`, `alignItems`, `justifyItems`, `alignContent`, `justifyContent`, `gap`(`gap`), `padding`, `gridTemplateColumns`·`gridTemplateRows`(트랙과 이름 붙은 줄), `gridTemplateAreas`, `gridAutoColumns`, `gridAutoRows`, `gridAutoFlow`, `direction`, `contain` |
| `Box` 안의 모든 요소 | `position`, `inset`, `width`·`height`(`size`), `minWidth`·`minHeight`(`min_size`), `maxWidth`·`maxHeight`(`max_size`), `aspectRatio`, `boxSizing`, `margin`, `flexGrow`, `flexShrink`, `flexBasis`, `alignSelf`, `justifySelf`, `gridRow`, `gridColumn`, `float`, `clear` |
| `position`이 `absolute`나 `fixed`인 요소 | `anchor`(기준으로 삼을 요소의 키. taffy에 없는 확장) |
| `Box` | `group`(PPTX에 그룹으로 쓰는지), `area`(슬라이드 레이아웃의 개체 틀 하나, `{ placeholder: { type, idx } }`. 슬라이드 루트의 직계 `Box`가 그 개체 틀의 적용 위치와 크기를 받고, 그 `Box`는 `position` · `inset` · `width` · `height`를 쓰지 않는다. 짝은 슬라이드의 개체 틀처럼 찾고, 슬라이드 레이아웃에 짝이 없으면 마스터의 같은 종류 개체 틀이다) |

- **음수 간격**: `gap`은 음수 길이(`"-0.5cm"`)일 수 있고, 항목은 그 값만큼 겹친다. 간격은 그 방향에서 가장 작은
  항목 크기의 음수보다 커야 하므로 각 항목의 시작 위치는 앞 항목의 시작 위치보다 뒤에 놓인다. 하한 이하의 간격은 배치 진단 `gap-below-limit`으로 보고한다. 크기를 정하지 않은 배치는 겹친 만큼
  작아진다. 겹친 부분은 항목 순서대로 그려 뒤 항목이 앞 항목 위에 놓인다. PPTX에는 배치한 좌표를 쓰므로 내보내기는
  양수 간격과 같다. `ChevronSteps`의 음수 `marginLeft`와 같은 모양을 배치 props만으로 만든다.
- **루트 배치에 참여하는 요소**: 슬라이드 루트의 직계 자식은 항목 props가 있거나 `Box`일 때만 루트
  배치에 참여한다. 그 밖의 요소는 `frame`이나 상속한 위치에 그대로 놓인다.
- **배치하는 도형 트리**: `Box`는 마스터, 슬라이드 레이아웃, 슬라이드의 도형 트리에만 놓인다. 그룹과
  발표자 노트, 노트 마스터, 유인물 마스터의 도형 트리는 배치하지 않으므로 `Box`와 `Box`로 전개되는
  라이브러리 컴포넌트를 받지 않는다. `Box`는 도형, 그림, 그래픽 프레임, 연결선, 그룹과 `Box`를 배치하고
  그 밖의 자식은 받지 않는다.
- **루트 props의 상속**: 마스터, 슬라이드 레이아웃, 슬라이드에 쓴 루트 props는 prop마다 가까운 쪽이
  이긴다([model.md](model.md) 「상속」). 이 props는 PPTX에 쓰지 않는다.

- **평가 순서**: 테마 → 마스터 → 슬라이드 레이아웃 → 슬라이드. 슬라이드의 텍스트 측정은 상속한 적용
  값(글꼴, 크기, 줄 간격, 본문 여백, 단, 자동 맞춤)을 쓰므로 상속의 출처가 먼저 평가되어야 한다.
- **측정**: 텍스트 높이는 `typeslides-text`가 적용 값으로 계산한다. 텍스트 영역은 도형 기하의 텍스트
  사각형에서 본문 여백을 뺀 영역이다.
- **기록**: `Box` 안의 요소는 계산한 위치와 크기를 `a:xfrm` 작성 값으로 기록한다. 개체 틀도 같아서,
  `Box` 안의 개체 틀은 슬라이드 레이아웃의 위치를 덮는다. `Box` 밖에 있고 `frame`이 없는 개체 틀은
  `a:xfrm`을 쓰지 않아 위치를 상속한다.
- **크기 지정**: `Box` 안의 자식은 `frame`을 쓸 수 없고, 크기는 위 표의 항목 props로 지정한다.
  `frame`과 항목 props를 함께 쓰면 모델 검증이 거부한다.
- **자동 맞춤**: 도형 크기 조정(`spAutoFit`) 도형의 높이는 배치가 정한 너비에서 자동 맞춤이 정한
  높이(텍스트와 여백이 필요한 높이의 (1 + 5/512)배)이고, 배치도 그 높이로 형제를 배치한다. 텍스트
  축소(`normAutofit`) 도형의 크기는 배치가 정하고, 축소 비율과 줄 간격 감소는 자동 맞춤이 정한다.
  100 %와 0은 기본값이므로 `fontScale`과 `lnSpcReduction`을 쓰지 않는다. `Box` 밖에서 자기 상자를
  쓰는 도형은 `autofit` prop(`"shrink"` · `"shape"`)으로 맞춤을 요청한 것만 같은 함수로 맞추고, 원본에
  적힌 값은 그대로 둔다([model.md](model.md) 「자동 맞춤」). `frame`의 `height`는 `autofit="shape"`인
  도형에서만 생략할 수 있고, 그 밖의 도형은 생략하면 레지스트리가 거부한다. 내보낸 PPTX에는 요청이 아니라
  빌드가 맞춘 결과(축소 비율과 줄 간격 감소, 맞춘 높이와 옮긴 위치)를 쓴다.
- **표**: `Box` 안의 표 그래픽 프레임의 너비는 열 너비(`a:gridCol/@w`)의 합이고, 높이는 행 높이의
  합이다. 행 높이는 작성한 높이(`a:tr/@h`), 그 행 셀들의 텍스트 높이(셀 위아래 여백 포함), 행의 최소
  높이 가운데 가장 큰 값이다. 최소 높이는 그 행에서 시작하는 셀의 위쪽 여백과 그 행에서 끝나는 셀의
  아래쪽 여백을 더한 값을 열마다 구해, 가장 큰 값에 2포인트를 더한 높이다(PowerPoint 16.114에서 측정).
  텍스트 방향을 돌린 셀(`a:tcPr@vert`)은 텍스트 높이를 요구하지 않는다
  (`testing/powerpoint-probes/table-vertical-cells`). 여러 열에 걸친 셀은 그 열들의 너비 합에서
  줄을 바꾸고, 병합으로 가려진 셀은 측정하지 않는다.
  여러 행에 걸친 셀이 그 행들의 높이 합보다 높으면 모자란 높이를 마지막 행에 더한다(SlideGlance 1의
  PowerPoint 측정 `probes/table-rows.pptx`). 배치가 다른 너비를 주면 열 너비를 같은 비율로 조정하고,
  더 큰 높이를 주면 행 높이를 같은 비율로 늘려 `a:gridCol/@w`와 `a:tr/@h`에 기록한다.
- **넘침**: 최대 크기, 비율, 퍼센트 크기 때문에 텍스트 도형의 최종 크기가 측정 크기보다 작아지면, 문서
  빌드가 최종 크기에서 텍스트를 다시 측정하고 넘친 높이를 에이전트용 배치 정보에 기록한다.
- **그룹**: 작성한 `Group`의 자식 좌표계는 그룹의 위치, 크기와 같게 쓴다(`a:chOff` = `a:off`,
  `a:chExt` = `a:ext`).
- **연결선**: `from`과 `to`로 양 끝을 도형에 연결하고 `frame`을 쓰지 않은 연결선은 빌드가 두 연결 지점 사이의 경로를
  계산해 상자와 기하를 쓴다. `Box` 안, 그룹 안, 슬라이드에 바로 놓은 연결선에 모두 적용하며, 도형의 위치는 배치가 정한
  상자, 작성한 `frame`, 개체 틀이 상속한 위치에서 읽는다. 연결선과 도형이 서로 다른 그룹에 있으면 연결선이 있는 그룹의
  좌표로 바꿔 계산한다. 도형을 옮기는 편집은 그 도형의 `frame`만 고치고, 연결선의 경로는 그 슬라이드를 다시 빌드할 때
  새로 정해진다.
  - 직선 연결선은 두 연결 지점을 잇는 상자에 쓰고, 끝 지점이 있는 쪽으로 상자를 뒤집는다(`flipH`, `flipV`).
  - 꺾인 연결선과 곡선 연결선은 PowerPoint 16.114가 도형을 옮길 때 다시 정하는 경로로 쓴다(연결선 2,016개로 측정).
    `geometry`에 쓴 프리셋은 꺾인 선인지 곡선인지만 정하고, 구간 수에 따라 `bentConnector2`~`bentConnector5`(곡선은
    `curvedConnector2`~`curvedConnector5`) 가운데 하나로 쓴다. 연결선은 도형에서 0.25인치 떨어진 곳에서 처음 꺾이고, 돌아서
    지나는 도형과도 0.25인치를 띄운다. 두 도형 사이의 틈을 지나는 구간은 틈의 가운데에 놓인다. 연결 지점의 방향은 프리셋이
    정한 각도에 도형의 뒤집기와 회전을 더해 가장 가까운 90도로 맞추고, 도형이 차지하는 영역은 회전하기 전의 상자로 계산한다.
    가운데(50%)에 있는 꺾임은 조정값으로 쓰지 않는다. 높이나 너비가 0인 상자에는 꺾임을 비율로 쓸 수 없으므로 1포인트를
    준다. 서로 마주 보는 두 지점의 높이가 같으면 꺾임이 없는 직선이므로 높이 0으로 쓴다.
  - `geometry`에 조정값을 함께 쓴 연결선은 프리셋과 조정값을 그대로 두고 상자만 두 지점 사이로 쓴다.
  - `frame`을 쓴 연결선과 한쪽 끝만 연결한 연결선은 작성한 상자를 그대로 쓴다. 발표자 노트, 노트 마스터, 유인물 마스터,
    대체 콘텐츠의 도형 트리는 배치하지 않으므로 그 안의 연결선은 `frame`을 써야 하고, 쓰지 않으면 `required-missing`이다.
    도형에 없는 연결 지점 번호는 `reference-dangling`이다.
- **쌓임 순서**: 원문의 자식 순서가 도형 트리 순서다.
- **반올림**: [model.md](model.md) 「단위」의 규칙을 따른다.
- **편집**: 배치 결과는 출처가 없는 계산 값이다. `Box` 안의 요소를 화면에서 옮기면 순서, 그리드 위치,
  span, 간격, `inset` props를 고친다([architecture.md](architecture.md) 「편집」).
- **PPTX에 쓰는 형식**: `Box`는 PPTX에 남지 않고, 자식은 슬라이드 도형 트리에 평평한 도형으로
  놓인다. `group` prop이 있는 `Box`는 그룹(`p:grpSp`)으로 쓰고, 그룹의 위치와
  크기는 자식을 감싸는 사각형이다. 그룹 안에는 개체 틀, 표, 차트도 둘 수 있다. PowerPoint 화면은
  이런 그룹을 만들지 못하게 하지만, 파일에 있는 그룹은 복구 없이 열고 다시 저장해도 유지하며, 그룹
  안의 개체 틀도 슬라이드 레이아웃을 상속해 그린다([model.md](model.md) 「도형과 기하」).

## 가져온 PPTX의 TSX

`typeslides import`와 `typeslides_doc::import_pptx`는 PPTX를 덱 폴더로 바꾼다. 패키지를 패키지 writer가 쓰는
덱으로 되돌리고(`typeslides_pptx::disassemble`), 그 덱을 만드는 컴포넌트 트리로 바꾼 뒤
(`Registry::deck_nodes`), 기본 컴포넌트만 쓴 TSX로 출력한다(`typeslides_author::print_deck`).
`deck.tsx`가 마스터마다 `masters/`, 슬라이드마다 `slides/`의 모듈을 가져오고, 파트가 가리키는 파일은
덱 경로 그대로 그 옆에 둔다.
이 절의 기본 컴포넌트 형식은 `typeslides import --literal`이 쓰고, `typeslides import`는 기본으로 이 트리를 라이브러리
컴포넌트, `Box`, 공유 스타일로 재구성해 쓴다([import-restructuring.md](import-restructuring.md)).

| 원래 내용 | TSX |
| --- | --- |
| 슬라이드, 레이아웃, 마스터의 공통 슬라이드 데이터 | 도형은 자식, 나머지는 `cSld` prop. 도형 트리 자체의 속성은 `cSld.spTree` |
| 차트를 보여 주는 그래픽 프레임 | `Chart`와, 자식으로 둔 차트 스타일, 차트 색, 차트 안 도형, 테마 재정의 파트. 프레임은 `graphicFrame`으로 그대로 두고, 통합 문서가 없는 차트는 `workbook={false}` |
| 확장 차트를 보여 주는 그래픽 프레임 | `ExtendedChart`와, 자식으로 둔 차트 스타일, 차트 색, 테마 재정의 파트. 프레임은 `graphicFrame`으로 그대로 둔다 |
| SmartArt를 보여 주는 그래픽 프레임 | `Diagram`과, 자식으로 둔 그 파트들 |
| 메모와 메모 작성자 | 메모 파트와 작성자 파트의 스키마 목록 컴포넌트. 메모 글의 링크는 `rId`에 주소나 `slide:<키>`를 쓰고, 빌더는 메모 파트의 관계로 만든다 |
| 태그 목록 참조 | 이름이 오름차순이면 `{ 이름: 값 }`, 아니면 목록 순서대로 `[[이름, 값], ...]` |
| 프레젠테이션 속성, 보기 속성, 표 스타일, 유인물 마스터 | `Presentation`의 자식 |
| 문서 속성과 축소판, 프린터 설정, 사용자 지정 XML 데이터 | `Presentation`의 `documentFiles`, `printerSettings`, `customXml` |
| 스마트 태그, 테마 변형 | `Presentation`의 `smartTags.rId`(스마트 태그 바이너리 파일의 덱 경로), `Presentation`의 자식 `ThemeVariantList`(각 `themeVariant`의 `rId`는 테마 관리자 파일의 덱 경로). 파트 관계는 빌더가 만든다([model.md](model.md) 「발표자 노트, 메모, 섹션, 프레젠테이션 정보」) |
| 모델이 모르는 파트 | `Presentation`의 `preservedParts`. 파트 관계 형식, 내용 형식, 자기 파트 관계를 읽은 그대로 두고, 관련 짓는 파트를 파트 식별(`presentation`, `slide:<키>` 등)로 가리킨다 |
| 모델이 모르는 요소 | `Preserved` |
| 마크업 호환성 속성(`mc:Ignorable`, `mc:PreserveAttributes` 등 접두사 목록을 값으로 갖는 속성) | 그 요소 컴포넌트의 `markupCompatibility`(`{ ignorable: "mv", preserveAttributes: "mv:*" }`). 목록이 이름 짓는 접두사 가운데 컴포넌트가 같은 네임스페이스로 연결하지 않는 것은 `namespaces`(`{ mv: "urn:schemas-microsoft-com:mac:vml" }`)에 선언을 적고, 빌더는 그 요소에 선언을 쓴다 |
| 마스터, 슬라이드 레이아웃, 슬라이드, 발표자 노트의 도형 트리 요소 | 모든 요소에 `key`. 키는 개체 틀의 종류, 텍스트의 첫 단어들, 이름, 컴포넌트와 순서에서 정한다([import-restructuring.md](import-restructuring.md) 「키」) |
| 도형 번호로 도형을 가리키는 필드(타이밍 대상, 연결선 끝, 컨트롤, OLE 개체) | `cNvPr/@id`가 그 번호인 도형의 키. 그런 도형이 없는 값과 VML 도형 아이디는 쓴 그대로 |
| `inkXml` 관계로 연결한 잉크 파일 | 콘텐츠 파트의 `rId`에 `inkXml:`을 붙인 파일 경로(`inkXml:ink/ink1.xml`). 접두사가 없는 경로는 사용자 지정 XML 관계의 잉크로 쓴다([model.md](model.md) 「그림과 미디어」) |
| 스킴 없는 외부 대상(연결한 통합 문서 `Книга1`, Windows 경로) | 대상 앞에 `external:`을 쓴다(`external:Книга1`). 접두사가 없으면 덱 폴더의 파일 경로로 읽는다. 패키지 바깥의 통합 문서를 가리키는 `c:externalData`는 빌더가 OLE 개체 관계로 연결한다 |
| 테마, 테마 재정의, 표 스타일, SmartArt 데이터·그림 파트가 참조하는 그림 | 각 파트 컴포넌트(`Theme`, `ThemeOverride`, `TableStyleList`, `Diagram`의 자식)의 `rEmbed`에 덱 경로. 빌더는 그 파트의 관계로 만든다. HD Photo 파일(`.wdp`)은 `hdphoto` 관계로 연결한다 |
| 요소의 기본과 다른 관계 형식으로 연결한 미디어 파일 | `a:videoFile`은 비디오, `a:audioFile`은 오디오, `p14:media`는 미디어 관계로 파일을 연결한다. 패키지가 다른 관계 형식으로 연결했으면 `rLink`나 `rEmbed`의 경로 앞에 그 형식의 이름과 `:`을 쓴다(`video:media/clip.mp4`, `audio:`, `media:`). 기본 형식이면 경로만 쓰고, 빌더는 쓴 형식으로 관계를 만든다 |

빌더는 이 형태를 다시 같은 덱으로 만든다. 같은 패키지 폴더에 이미 있는 파일은 이름을 유지하고, 기록한
자식 순서는 남은 자식에 맞춰 조정하므로 대체 내용과 보존 조각이 원래 위치에 쓰인다. TSX에 기록되는 위치는
대체 내용과 보존 조각의 위치뿐이다. 원래 패키지가 스키마 순서와 다르게 둔 자식 순서는 TSX에 남지 않고,
빌더는 편집한 노드처럼 스키마 순서로 쓴다. Strict 패키지는
ECMA-376의 Strict와 Transitional 대응 표대로 읽고, `Presentation`의 `package`(`{ kind, strict }`)에 그 사실을
남겨 Strict로 다시 쓴다. `package.kind`는 쇼, 서식 파일, 매크로 사용 패키지 같은 패키지 형식이다.

## 거부 대상

- `style`, `className`, 이벤트 처리기, HTML과 SVG 요소는 [architecture.md](architecture.md)
  「저작」의 단계별 거부를 따른다.
- `Unknown` 토큰을 쓰는 prop은 없다.
- 보존 조각(opaque fragment)은 `Preserved`로만 참조하고, 참조할 수 있는 것은 PPTX를 TSX로 변환할 때
  만든 보존 파일뿐이다([model.md](model.md) 「모르는 XML의 보존」).

## registry 생성 결과

컴포넌트 정의는 `typeslides-registry` 한 곳에만 있고, 아래 결과는 모두 그 정의에서 만든다. 생성 파일은
`cargo run -p typeslides-registry --example generate`로 다시 만들고, 커밋된 파일이 생성 결과와 다르면
시험이 실패한다.

| 결과 | 쓰는 곳 |
| --- | --- |
| TypeScript 타입(`packages/components/src`의 `index.d.ts`, `primitives/<영역>.d.ts`, `preserved.d.ts`, `schema.d.ts`) | `@typeslides/components`와 그 하위 진입점 |
| 라이브러리 컴포넌트의 계약 타입과 태그 이름(`packages/library/src`), 계약 · 디자인 · 역할 대응의 `const` 표(`src/library/generated.rs`), 컴포넌트와 패턴 카탈로그(`packages/library/catalog`) | `@typeslides/library`, registry, `typeslides catalog`([component-model.md](component-model.md) 「생성 결과」) |
| 진입점별 컴포넌트 이름(`components.js`, `primitives/<영역>.js`, `preserved.js`)과 등록된 컴포넌트 목록(`registered.js`) | JSX 런타임의 실행 단계 검사 |
| 카탈로그(`catalog/index.json`, `catalog/cards.json`, `catalog/card-details.json`, `catalog/plan.schema.json`)와 자식 규칙(`child-rules.json`) | `typeslides catalog`, MCP, 시험([agent-authoring.md](agent-authoring.md) 「생성 결과」) |
| 모델 검증 규칙(`crates/typeslides-model/src/references/generated.rs`: 같은 파트의 도형을 가리키는 요소와 속성) | 모델의 링크 무결성 검사. 가져오기는 파트에 없는 도형을 가리키는 참조를 읽기 발견 사항으로 보고한다 |
| TSX 출력 표(`TSX_MODULES`: 모듈로 나눠 쓰는 컴포넌트와 그 폴더 · 가져오기 이름 · 모듈 이름의 출처. 컴포넌트마다 가져올 진입점) | `typeslides-author`의 TSX 출력기 |
| 컴포넌트와 모델 필드의 대응 덤프 | [coverage.md](coverage.md)의 커버리지 표 컴포넌트 열 |

**TSX 출력기**는 노드 트리를 TSX로 출력한다. 모델에서 바로 만든 트리는 기본 컴포넌트만 쓰고, 가져온 덱의
재구성한 트리는 라이브러리 컴포넌트, `Box`, 모듈 수준 상수와 작성자 컴포넌트 참조도 쓴다
([import-restructuring.md](import-restructuring.md)). 출력은 결정적이고, 같은 트리는 같은 원문을 낸다. 출력기의 결과를 다시 평가하면 같은 모델이 나와야 하며, [coverage.md](coverage.md)의
컴포넌트 왕복 시험이 이를 검사한다. 가져온 PPTX도 같은 출력기로 TSX로 변환하고, 그 뒤로는 작성한
덱과 같은 방식으로 편집한다.
