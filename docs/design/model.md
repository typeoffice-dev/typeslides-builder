# TypeSlides 모델 설계

이 문서는 `typeslides-model`과 그 DrawingML 부분인 `typecore-model`이 PPTX 패키지 하나의 내용 전체를 Rust
타입으로 표현하는 방식을 정한다. 다루는 내용은 범위, 모델 요소와 값의 구분, XSD 구성과 Rust 타입의 대응 규칙, 패키지 구성,
식별자, 단위, 상속, 텍스트·도형·표·차트·SmartArt·미디어·애니메이션의 표현, 모르는 XML의 보존,
모델 검증이다. 컴포넌트와 props의 대응은 [components.md](components.md), 누락이 없음을 기계로
증명하는 방법은 [coverage.md](coverage.md), 크레이트 구성과 결정 대기 항목은
[architecture.md](architecture.md)에 있다.

## 범위

모델은 ECMA-376 5판 전환형(transitional) 스키마가 정의하는 PresentationML과 DrawingML의 모든
요소, 속성, 열거값과, Open XML SDK가 정의한 PowerPoint와 DrawingML 확장을 표현한다. 「모두
지원한다」의 판정 기준은 아래 「모델링」 등급 네임스페이스의 모든 행에 모델 필드와 컴포넌트 prop이
있는 것이고, [coverage.md](coverage.md)의 커버리지 표가
이를 기계로 판정한다.

| 등급 | 대상 | 모델의 처리 |
| --- | --- | --- |
| 모델링 | PresentationML(`p`), DrawingML 본체(`a`), 차트(`c`), 차트 그림(`cdr`), SmartArt 다이어그램(`dgm`), 그림(`pic`), 잠긴 캔버스(`lc`), 수식(`m`), 관계 참조(`r`), OPC 패키지(내용 형식, 관계), 마크업 호환성(`mc`) | 모든 행을 타입 필드로 표현한다 |
| 모델링 | Open XML SDK가 정의한 PowerPoint와 DrawingML 확장 네임스페이스 전부(`p14`, `p15`, `p188`, `a14`, `a16`, `asvg`, `am3d`, `cx`, `cs` 등). 목록은 SDK의 스키마 설명에서 PresentationML 패키지의 파트에 나올 수 있는 네임스페이스를 골라 만들고, 고른 규칙과 함께 TypeCORE의 `testing/schemas/open-xml-sdk`에 둔다 | 모든 행을 타입 필드로 표현한다 |
| 모델링 | SDK가 설명하지 않고 MS-PPTX가 스키마를 공개한 확장 네임스페이스(모핑 화면 전환의 `p159`). MS-PPTX의 스키마를 SDK 설명 형식으로 다시 쓴 보충 설명을 TypeCORE의 `testing/schemas/ms-pptx`에 두고, 생성기, 커버리지 표의 행 목록, 스키마 인스턴스 생성기가 SDK 설명과 함께 읽는다 | 모든 행을 타입 필드로 표현한다 |
| 보존 | 스키마가 없는 네임스페이스(위 목록 밖의 확장) | 보존 조각으로 순서와 바이트를 유지하고 그리지 않는다. 말뭉치에서 이에 해당하는 것은 Mac DrawingML 확장(`ma14:wrappingTextBoxFlag`), 개정 정보 파트(`p1510:revInfo`), VML의 ActiveX 속성(`urn:schemas-microsoft-com:office:activation`), 사용자 지정 XML 항목의 SharePoint 메타데이터 네임스페이스뿐이고, 나머지는 선언만 있거나(`c16r2`, Mac VML) `mc:Choice`가 요구하는 이름으로만 쓰인다(`cx1`, `cx2`, `REQUIRED_ONLY_NAMESPACES`). PowerPoint 16.114도 이들을 그리지 않는다: `ma14:wrappingTextBoxFlag` 여섯 개를 지운 사본과 원본(`zenodo/4139321-…`)의 PDF가 모든 쪽에서 같다 |
| 바이너리 보존 | 차트의 내장 통합 문서(SpreadsheetML), OLE 개체의 내장 패키지, 잉크(InkML), VML 레거시 그림, VBA 프로젝트 | 바이트를 그대로 보존한다. VBA 프로젝트는 실행하지 않고, 매크로 사용 패키지(`.pptm` · `.ppsm` · `.potm`)는 그 형식 그대로 다시 쓴다(아래 「패키지 형식」). 차트 데이터를 작성하거나 바꾸면 통합 문서를 새로 만들고(「차트」), 뷰어가 잉크를 저장하거나 고치면 그 콘텐츠 파트의 InkML을 새로 쓴다(viewer.md 「잉크 저장」) |
| 모델링 | Strict 형식(`http://purl.oclc.org/ooxml/...` 네임스페이스) 패키지 | 네임스페이스를 전환형으로 바꾸고 값 표기를 정규화해 읽는다. 덱은 Strict로 읽었다는 사실(`Deck::strict`)을 기억하고, 쓸 때 네임스페이스와 관계 형식을 Strict 형태로 바꾸고 Strict 스키마가 백분율 문자열만 받는 값을 그 문자열로 다시 쓴다 |
| 조건부 유지 | 디지털 서명 파트 | 덱에서 새로 쓴 패키지에서는 서명이 무효이므로 서명 원본 파트와 서명 파트를 덱에 두지 않고, 서명을 쓰지 않는다는 경고를 가져오기 결과(`Disassembled::warnings`)에 기록한다. 원래 파일에 편집을 덮어쓸 때(`merge_parts`, `set_slides_hidden`)는 서명이 서명한 파트의 다이제스트가 모두 그대로인 서명만 남기고, 깨진 서명은 원본 파트, 관계, 내용 형식과 함께 빼며 경고를 돌려준다 |
| 물어서 복구 | 손상된 패키지: 끝 레코드나 중앙 디렉터리 일부를 잃은 ZIP, 관계가 요구하는 내용 형식이 없는 파트, 프레젠테이션이나 마스터의 목록에 있지만 관계나 파트를 잃었거나 내용이 중간에서 잘린 슬라이드 · 마스터 · 슬라이드 레이아웃, 테마 관계를 잃은 마스터, 없는 발표자 노트 마스터와 발표자 노트, 어느 마스터의 목록에도 없는 슬라이드 레이아웃을 따르거나 슬라이드 레이아웃 관계를 잃은 슬라이드, 프레젠테이션의 슬라이드 목록에 두 번 이상 있는 슬라이드 파트, PowerPoint가 읽지 않는 종류의 그래픽 프레임(`a:graphicData`의 `uri`가 PowerPoint가 읽는 URI 밖인 프레임. PowerPoint가 읽는 URI는 차트, 차트 그림, 다이어그램, 잠긴 캔버스, 그림, 표, 프레젠테이션 그림, 슬라이드의 포함 개체이고, Microsoft Office 확장 이름 공간의 URI는 읽는 것으로 본다)을 담은 슬라이드 | PowerPoint 16.114처럼 복구할지 묻는다: `PptxError::NeedsRepair`로 거부하고, `Unlocking::repair`를 주면 PowerPoint의 복구처럼 고친다. ZIP은 로컬 헤더에서 항목을 다시 찾고, 파트에는 관계가 요구하는 내용 형식을 주고, 없는 파트는 다음과 같이 다시 만든다(`testing/powerpoint-probes/missing-parts`에서 측정). 없는 슬라이드 레이아웃은 마스터 목록의 같은 순서에 이름 없는 제목 · 텍스트 슬라이드 레이아웃(`tx`)으로 다시 만들고, 그 슬라이드 레이아웃을 따르던 슬라이드는 마스터 목록 끝에 추가한 도형 없는 슬라이드 레이아웃 하나를 함께 따른다. 슬라이드 레이아웃을 찾을 수 없는 슬라이드도 내용을 그대로 두고, 첫 마스터의 목록 끝에 같은 방법으로 추가한 슬라이드 레이아웃을 따른다. 없는 마스터와 테마 관계를 잃은 마스터는 기본 마스터와 기본 테마로 다시 만들고, 그 마스터의 슬라이드 레이아웃은 되살리지 않는다. 없는 발표자 노트 마스터도 기본 발표자 노트 마스터로 다시 만들고 발표자 노트는 그대로 둔다. 발표자 노트 파트가 없는 슬라이드는 내용을 그대로 두고 발표자 노트 없이 연다. 없는 슬라이드는 순서와 식별자를 그대로 둔 빈 슬라이드로 만든다: 첫 마스터의 첫 슬라이드 레이아웃을 따르고, 그 슬라이드 레이아웃의 개체 틀 가운데 날짜 · 바닥글 · 슬라이드 번호를 뺀 나머지를 내용 없이 담으며, 발표자 노트는 남지 않는다. 슬라이드 목록에 두 번 이상 있는 파트는 첫 항목의 슬라이드로 읽고, 뒤의 항목은 순서와 식별자를 그대로 둔 빈 슬라이드로 만든다(`repair_again.rs`, `testing/powerpoint-probes/sections`의 `part-twice`에서 측정). 그래서 같은 슬라이드를 여러 번 적은 파일도 그 내용은 한 번만 담는다. 추가하는 파트는 만드는 대로 읽기 한도로 세고, 한도를 넘으면 `PptxError::Limit`로 멈춘다. 다시 찾은 항목은 평소 읽기와 같게 읽기 한도로 센다: 로컬 헤더마다 항목 수에 넣고, 파트 하나·XML 파트 하나·패키지 전체·XML 전체의 남은 한도로 풀 크기를 막고, 관계 파트는 관계 수를 센다. 읽지 않는 종류의 그래픽 프레임을 담은 슬라이드는 PowerPoint 16.114처럼 슬라이드 전체를 비운다: 그 슬라이드가 속한 마스터의 첫 슬라이드 레이아웃을 따르는 빈 슬라이드로 바꾸고, 관계도 그 슬라이드 레이아웃 하나만 남긴다(측정: 그림 · 표 · 다른 도형이 있던 슬라이드가 빈 슬라이드가 되고 슬라이드 수는 그대로다). 질문의 이유는 그 프레임의 URI를 적는다. 고친 내용은 진단으로 남긴다. 고친 패키지를 다시 쓰는 쪽(복구하고 연 덱에 그린 잉크의 내보내기)은 `repair_zip`으로 같은 복구를 한 ZIP 바이트를 받으며, 읽기 한도는 같고 손상이 없으면 받은 바이트가 그대로 나온다. ZIP으로 시작하지 않는 파일은 복구를 묻지 않는다 |
| 바로잡아 읽음 | 섹션 목록(`p14:sectionLst`)이 슬라이드 목록과 맞지 않는 프레젠테이션 | 덱은 모든 슬라이드를 한 섹션에만 둔다. PowerPoint 16.114와 같은 규칙으로 섹션을 다시 나눈다(`sections.rs`, `testing/powerpoint-probes/sections`에서 측정). 슬라이드 순서는 슬라이드 목록을 따른다. 섹션은 그 섹션에 적힌 첫 슬라이드에서 시작하고, 다음 섹션이 시작하기 전의 슬라이드를 모두 담는다. 첫 슬라이드가 어느 섹션에도 없으면 목록의 첫 섹션에 넣는다. 슬라이드가 없는 섹션은 목록에서 그 뒤에 있는 섹션 앞에 두고, 뒤의 섹션에 모두 슬라이드가 없으면 끝에 둔다. 한 슬라이드가 두 번 적혀 있으면 섹션을 모두 뺀다. 바로잡은 내용은 가져오기 결과의 진단(`Disassembled::findings`)에 적는다. 열린 파일에 숨김 상태와 잉크를 쓸 때(`set_slides_hidden`, `set_slide_ink`)는 덱에서의 순서가 아니라 슬라이드 목록의 식별자(`SlideId`)로 슬라이드 파트를 찾는다. 그 식별자가 목록에 없거나 두 번 있으면 쓰지 않고 오류를 돌려준다 |
| 변환해 읽음 | 이진 프레젠테이션(`.ppt` · `.pps` · `.pot`, MS-PPT가 정하는 복합 파일의 `PowerPoint Document` 스트림) | PowerPoint 16.114가 PPTX로 저장할 때와 같은 파트로 바꾼 다음 그 파트를 읽는다: 주 마스터마다 슬라이드 마스터와 테마, 슬라이드 레이아웃, 슬라이드, 발표자 노트, 유인물 마스터, 그림 저장소의 그림, 텍스트의 언어와 글꼴(동아시아 문자와 복합 문자는 따로)과 탭 위치와 줄 바꿈 규칙, 단락의 자동 번호와 그림 글머리 기호, 텍스트 그림자의 색, 파일에 포함된 글꼴, 날짜와 슬라이드 번호 필드, 슬라이드와 발표자 노트에 머리글과 바닥글 설정이 놓는 개체 틀, 표, 화면 전환과 애니메이션(타임라인이 없는 슬라이드는 PowerPoint 2002 이전 버전이 도형마다 적는 효과로 타임라인을 만든다), 소리와 동영상, 포함 개체와 연결 개체, 메모, 쇼 설정과 재구성한 쇼, 인쇄 설정, 보기 설정(창의 배율과 위치, 안내선, 격자 간격, 마지막 보기), 슬라이드와 마스터와 발표자 노트의 이름과 태그, 도형의 잠금과 흑백 모드와 태그, 프레젠테이션의 태그, 문서 속성(제목과 작성자 같은 요약 정보와 사용자가 이름 붙인 속성, `binary/properties.rs`), 도형과 텍스트의 동작. 여러 슬라이드가 같은 노트를 가리키면 그 노트의 태그도 슬라이드마다 파트로 만들고, 변환이 담을 수 있는 양에서 뺀다. 격자 간격이 없는 파일은 PowerPoint처럼 72,008 EMU(2 mm)로 쓰고, 개체 맞춤 설정은 슬라이드 보기의 값을 노트 보기에도 쓴다. 도형이 속성을 생략하면 MS-ODRAW가 그 속성에 정한 기본값을 쓰고, 파일이 그리기 전체에 적어 둔 기본값(`OfficeArtDggContainer`)은 적용하지 않는다. 텍스트의 그림자는 이전 형식에 있는지 없는지만 적혀 있으므로, 텍스트 뒤의 색과 글자 색으로 PowerPoint와 같은 색을 정한다(`binary/shade.rs`). 이전 도형 종류의 조정값은 PowerPoint와 같은 식으로 계산한 프리셋의 조정값으로 바꾼다(`binary/preset/adjust.rs`). PowerPoint 2007 이후 버전은 이전 형식의 레코드 옆에 도형, 배경, 테마, 색 매핑, 슬라이드 레이아웃, 표 스타일의 새 형식 사본을 작은 패키지로 저장한다(`binary/newer.rs`). 도형의 위치와 텍스트와 동작은 이전 형식의 레코드에서 읽고, 채우기와 선과 효과는 사본에서 읽는다. 사본에는 텍스트의 글자가 지워진 채 길이와 서식, 소문자가 있던 위치만 남아 있다. 이전 형식의 텍스트가 사본과 길이, 단락, 두 형식이 함께 적는 서식에서 같으면 글자의 채우기 · 윤곽선 · 효과 · 강조 색 · 취소선 · 대문자 표시 · 자간과, 텍스트를 도형에 맞춰 줄이는 비율과 줄이기 전의 크기 · 간격을 사본에서 읽는다(`binary/newer/words.rs`). 대문자로 표시하는 글자는 이전 형식에 대문자로 적혀 있으므로, 사본이 소문자로 표시한 위치의 글자를 소문자로 되돌린다. 두 텍스트가 다르면 사본을 모르는 버전이 텍스트를 고친 것이므로 이전 형식의 서식만 쓴다. 소문자로 되돌릴 수 없는 글자(`ß`)가 그 위치에 있을 때도 PowerPoint 16.114처럼 이전 형식의 서식만 쓴다. 텍스트 스타일은 이전 형식에 다섯 수준까지만 있으므로 6~9수준은 사본에서 읽는다. 사본에 없는 수준은 마지막 수준을 되풀이하면서 한 수준마다 0.5인치씩 더 들여 쓰고, 사본이 없는 마스터의 본문과 기타 텍스트는 새 프레젠테이션의 6~9수준을 쓴다(`binary/levels.rs`). 이전 형식이 그림으로만 담은 표와 다이어그램은 사본의 그래픽 프레임으로 읽는다. 테마와 색 매핑은 사본의 색이 이전 형식의 색 구성표와 같을 때 사본에서 읽고, 다르면 색 구성표로 만든다. 슬라이드 레이아웃 사본은 주 마스터의 레코드에 있거나, 슬라이드 레이아웃을 마스터와 합쳐 저장한 별도의 주 마스터 레코드에 있다. 사본에는 제목과 텍스트 개체 틀만 있으므로 날짜 · 바닥글 · 슬라이드 번호와 그 밖의 도형은 주 마스터의 레코드에서 읽는다. 사본이 없는 파일에는 표준 슬라이드 레이아웃 11개를 만든다. 사본의 압축을 푼 크기의 합과 사본이 추가하는 파트는 읽기 한도로 세고, 읽지 못한 사본은 진단에 적고 이전 형식의 레코드로 만든다. 표는 표라고 표시된 그룹의 도형으로 만든다(`binary/table.rs`): 셀 사각형의 가장자리가 열과 행이 되고, 여러 열이나 행에 걸친 사각형은 병합한 셀이, 선은 그 선이 지나는 칸 양쪽의 테두리나 셀의 대각선이 된다. 셀이 겹치거나 빈칸이 남는 그룹은 표로 바꾸지 않고 그룹으로 읽고 진단에 적는다. RC4 CryptoAPI로 암호화한 파일은 암호로 열고, 작성자가 암호를 정하지 않은 파일은 묻지 않고 연다. PowerPoint 95 이전 형식과, 현재 사용자 스트림이 편집 기록을 가리키지 않거나 편집 기록이 순환하는 파일은 PowerPoint처럼 거부한다. 변환은 입력 크기와 스트림 크기를 읽기 한도로 막고, 만드는 파트를 만드는 대로 같은 한도로 세어 넘으면 `PptxError::Limit`로 멈춘다. persist 디렉터리는 스트림이 담을 수 있는 항목 수까지만 읽고, 같은 오프셋은 한 번만 복호화하며, 복호화하는 바이트의 합은 문서 스트림 길이를 넘을 수 없다. 같은 persist 식별자를 되풀이하는 슬라이드 목록 항목은 첫 항목만 쓴다. 파일에 있지만 읽지 않은 내용은 가져오기 결과의 진단(`Package::findings`)에 파트마다 한 건으로 적는다: 컨트롤, 읽지 못한 애니메이션이나 소리처럼 슬라이드에서 보이거나 들리는 내용은 그 슬라이드에 종류와 개수로, 매크로, 변경 암호처럼 프레젠테이션 전체에 속하는 내용은 프레젠테이션 파트에 적는다. 읽는 레코드와 적지 않는 레코드를 컨테이너마다 정해 두고(`binary/unread.rs`), 여기에 없는 레코드와 도형 속성은 번호로 적으므로 모르는 내용도 빠짐없이 적힌다. 레코드는 재귀 없이 읽고, 살펴본 바이트가 문서 스트림 길이의 두 배를 넘으면 겹친 레코드가 있다고 적고 멈춘다. 개요 텍스트는 그 텍스트를 가리키는 첫 도형 하나만 받고 복사하지 않고 공유하며, 파트를 쓰는 동안 그 파트가 담을 수 있는 바이트(XML 파트 · XML 전체 한도에서 남은 양)를 넘으면 쓰기를 멈추고 `PptxError::Limit`로 거부한다 |
| 암호로 읽음 | 암호로 보호한 패키지(MS-OFFCRYPTO가 정하는 복합 파일: 루트 저장소에 `EncryptionInfo`와 `EncryptedPackage` 스트림) | 암호(`Unlocking`)가 없으면 `PptxError::Encrypted`로 거부하고, 있으면 agile 암호화와 standard 암호화를 복호화한다. 틀린 암호, 권한 관리, 인증서 키는 `PptxError::Encryption`이다. agile 패키지의 무결성 정보(`dataIntegrity`)가 없거나 맞지 않으면 PowerPoint 16.114처럼 열지 묻고, `Unlocking::open_unverified`를 준 경우에만 열어 진단을 남긴다. 무결성 정보가 없는 standard 패키지는 묻지 않고 열되 확인할 수 없다는 진단을 남긴다. `encrypt`는 agile 암호화(AES-256, SHA-512)로 쓴다 |

### 패키지 형식

프레젠테이션 파트의 내용 형식이 패키지 형식(`Deck::package_kind`)을 정한다: 프레젠테이션(`.pptx`), 쇼(`.ppsx`),
서식 파일(`.potx`)과 각각의 매크로 사용 형식(`.pptm` · `.ppsm` · `.potm`). 덱은 읽은 형식을 기억하고 그 내용 형식으로 다시
쓰며, 가져온 TSX에서는 `Presentation`의 `package.kind`가 이를 적는다(프레젠테이션이면 적지 않는다). 매크로 사용 패키지의
VBA 프로젝트(`vbaProject.bin`)는 보존 파트로 바이트와 내용 형식을 그대로 옮기고 실행하지 않는다.

## 모델 요소와 값

모델은 모델 요소(model element)와 값(value)으로 이루어진다.

- **모델 요소**는 식별자가 있는 노드다. 편집기가 선택하는 대상, 다른 노드가 참조하는 대상,
  형제 사이의 순서에 독립된 의미가 있는 대상이 모델 요소다.
- **값**은 모델 요소에 속한 속성 묶음이다. 식별자가 없고, 소유한 모델 요소와 함께 복사되고
  삭제된다.

모델 요소 하나에는 여러 XML 요소가 타입 필드로 들어 있다. 도형 요소 하나의 필드는 `p:nvSpPr`,
`p:spPr`, `p:style`, `p:txBody`이고, 그 아래의 `a:xfrm`, `a:solidFill`, `a:bodyPr`는 모두 값이다.
그래서 「컴포넌트는 모델 요소에 1:1로 대응한다」는 원칙은 XML 요소마다 컴포넌트를 둔다는 뜻이
아니다. 모델 요소의 종류마다 컴포넌트가 하나 있고, 값은 그 컴포넌트의 props다.

| 모델 요소 | XML |
| --- | --- |
| 프레젠테이션 | `p:presentation`과 패키지 수준 파트(`p:presentationPr`, `p:viewPr`, 표 스타일, 문서 속성, 사용자 지정 XML, 태그) |
| 테마 | `a:theme`, `a:themeOverride` |
| 마스터, 슬라이드 레이아웃, 슬라이드 | `p:sldMaster`, `p:sldLayout`, `p:sld` |
| 발표자 노트 마스터, 발표자 노트, 유인물 마스터 | `p:notesMaster`, `p:notes`, `p:handoutMaster` |
| 섹션, 사용자 지정 쇼 | `p14:section`, `p:custShow` |
| 도형 | `p:sp`, `p:grpSp`, `p:pic`, `p:cxnSp`, `p:graphicFrame`, `p:contentPart`, 그리고 `cdr`과 `lc` 아래의 같은 종류 |
| 문단, 텍스트 구간 | `a:p`, 그리고 문단 안의 `a:r`, `a:br`, `a:fld`, 수식 |
| 표 열, 표 행, 표 셀 | `a:gridCol`, `a:tr`, `a:tc` |
| 차트 요소 | 그림 영역의 차트 종류, 계열(`c:ser`), 축, 범례, 제목, 데이터 레이블 |
| SmartArt 데이터 점 | `dgm:pt` |
| 시간 노드 | `p:par`, `p:seq`, `p:excl`과 동작(`p:anim`, `p:set` 등). `presetClass`가 있는 노드가 PowerPoint 애니메이션 창의 효과 하나다 |
| 메모, 메모 작성자 | 레거시 메모와 최신 메모의 메모와 작성자 |

그림, 미디어, 글꼴, 내장 패키지의 바이트는 모델 요소가 아니라 자산(asset)이다. 자산은 내용 해시로
식별한다(「그림과 미디어」).

## XSD 구성과 Rust 타입의 대응

모델 타입은 XSD에서 한 번 생성하고, 그 뒤로는 손으로 고쳐 쓰는 원문으로 관리한다. 생성기는 아래 규칙으로
타입과 스키마 대응 선언을 만들고, `#[derive(Ooxml)]`이 스키마 대응 선언에서 읽기·쓰기 코덱과 대응 표를
만든다. 사람이 필드 이름이나 단위 타입을 고쳐도 스키마 대응 선언이 행을 가리키므로, derive가 바뀐 필드로
코덱과 커버리지 표를 다시 만든다. 시제품과 측정 결과는 `prototypes/model-generation`에 있다.

Open XML SDK의 스키마 설명이 특정 위치의 타입을 XSD보다 좁게 적은 곳(테마 색 체계의 색에서
`a:schemeClr`을 뺀 `a:CT_Color2`, 차트 `c:spPr`의 채우기에서 `a:grpFill`을 뺀 타입, `p:tnLst`를
`p:par` 하나로 줄인 타입, `p:progress`를 실수 값으로 줄인 타입, 다이어그램 정의 확장 목록의 `dgm:ext`)은
XSD 내용 모델로 넓힌다. 유효한 파일을 잃지 않고 읽기 위해서다. 스키마 인스턴스 왕복이 이런 위치를
찾는다([coverage.md](coverage.md)). 거꾸로 SDK가 문자열 목록으로만 적고 MS-ODRAWXML이 토큰 목록으로 정한
속성(차트 스타일의 `mods`)은 TypeCORE의 `tools/model-gen/sdk-corrections.json`이 그 토큰 목록 타입으로 고치고, 생성기와
스키마 인스턴스 생성기가 같은 수정을 읽는다. 같은 파일은 SDK가 이름을 잘못 적은 속성(MS-ODRAWXML이
한정하지 않는 `c16r3:CT_BooleanFalse`의 `val`)과 잘못 적은 자식(`c:chart` 확장 목록의 `c:ext`를
`c16r3:CT_DataDisplayOptions16`으로 적은 곳을 범용 `c:CT_Extension`으로)도 고치고, 커버리지 행도 그 이름을
쓴다. SDK가 설명한 요소를 [MS-PPTX]가 넣는 확장에 두지 않은 곳(`p:nvPr` 확장의 `p16:designElem`)은
TypeCORE의 `testing/schemas/ms-pptx`의 배치(`Placements`)가 넣는다. 한 요소 이름을 SDK가 여러 타입으로 적으면(`cs:title`은 차트
스타일의 `cs:CT_StyleEntry`이면서 어떤 입자도 두지 않는 `cs:CT_TitleProps`) 범용 확장 목록은 어떤 입자도 두지
않는 선언의 타입으로 읽는다. 다른 타입은 자기 상위 요소 안에서 읽힌다. 어떤 입자도 두지 않는 타입이 여럿이면
(`c16:filteredLitCache`) 범용 확장 목록은 그 타입을 모두 선택지로 담고, 요소가 담은 자식 요소를 모두
선언한 첫 타입으로 읽는다. derive가 만든 읽기 코덱, 스키마 인스턴스 왕복의 행 판정, registry의 XML 읽기가
같은 규칙을 쓴다.

생성기는 TypeCORE의 `tools/model-gen`이고, 생성한 타입은 네임스페이스 접두사마다 모듈 하나로 둔다. DrawingML 계열은
`crates/typecore-model/src/schema`에, PresentationML 계열은 `crates/typeslides-model/src/schema`에 있다.
PresentationML 계열을 생성할 때 쓰는 설정(ECMA-376 스키마 파일 목록, 생성 파일 머리글에 적는 생성기 이름, 문서 루트 표의
스키마 모듈과 파트를 읽는 `PartReader`)은 `scripts/model-gen.json`에 두고, `scripts/gates.sh`가 이 설정으로 패싯 표와 루트 표가
최신인지 검사한다. Open XML SDK의 스키마 설명이 내용 모델을 주지 않는 곳은 MS-PPTX와 PowerPoint가 쓰는
형태를 따라 손으로 채운다. `a14:m`은 문단 안에서 `m:oMathPara`나 `m:oMath`를 담고, 프레젠테이션 속성에서 수식 설정
`m:mathPr`를 담는다([MS-ODRAWXML] 2.3.1.11, 2.2.5). 도형 트리는 `p14:contentPart`를
`p:CT_ContentPart` 형태로 담고, 수식 런 `m:r`은 스키마가 호스트 문서에 맡긴 런 서식 위치(`w:EG_RPr`)에 `a:rPr`을 담는다(말뭉치의
PowerPoint 덱에서 확인). 수식 제어 문자 서식 `m:ctrlPr`의 같은 위치(`w:EG_RPrMath`)도 프레젠테이션에서
쓸 수 있는 런 서식이 `a:rPr`뿐이므로 `a:rPr`을 담는다.
슬라이드의 `p14:creationId`는 [MS-PPTX] 2.2.9에 따라 공통 슬라이드 데이터의 확장 목록(`p:cSld/p:extLst`)에
두며, PowerPoint도 그곳에 쓴다. SlideGlance 1은 이 요소를 슬라이드 자신의 확장 목록(`p:sld/p:extLst`)에 썼으므로
모델은 `p:CT_SlideExtension`에서도 이 요소를 타입으로 읽고, 덱으로 가져올 때 PowerPoint의 위치로 옮긴다. `a:blip` 안의
`a:xfrm`은 이를 두는 문서도 PowerPoint 저장본도 없으므로 타입으로 읽지 않고 보존 조각으로 남긴다.

| XSD 구성 | Rust 표현 | 규칙 |
| --- | --- | --- |
| 복합 타입 | 구조체 | 구조체마다 대응하는 복합 타입을 스키마 대응(schema binding)으로 선언한다. 타입 이름은 복합 타입 이름에서 `CT_`를 뗀 이름(`a:CT_TextParagraphProperties` → `TextParagraphProperties`)이다. 한 모듈 안에서 이름이 겹치면 뒤에 번호를 붙인다(`c:CT_Shape`와 겹치는 `c:ST_Shape` → `Shape2`). 필드 이름은 XML 이름을 snake case로 바꾼 이름(`marL` → `mar_l`, `p:nvSpPr` → `nv_sp_pr`)이다. XML 이름은 필드마다 스키마 대응에 둔다 |
| `xsd:sequence` | 스키마 순서의 필드 | 쓰기는 이 순서를 따른다 |
| `xsd:choice` | enum | 선택지마다 변형 하나. 여러 번 나올 수 있는 선택은 enum의 `Vec`이다 |
| `minOccurs="0"` 요소 | 자식 요소는 `Option<Box<T>>`, 단순 값은 `Option<T>` | 자식 구조체를 박스에 두어 구조체 크기가 자기 필드 수에만 비례하게 한다. 읽기는 값을 스택에 만들므로, 자식 트리를 값으로 두면 wasm 빌드의 1 MB 스택을 넘는다. 커밋된 덱 전체를 1 MB 스택에서 읽고 쓰는 시험과 원문 검사로 이 규칙을 검사한다 |
| `maxOccurs`가 1보다 큰 요소 | `Vec` | 순서를 보존한다 |
| 속성 | 필드 | 선택 속성은 `Option`으로 존재 여부를 보존한다. XSD 기본값은 저장하지 않고 적용 값을 계산할 때 쓴다. 파일이 생략한 속성은 다시 쓸 때도 생략한다 |
| `xsd:double` | `XsdDouble` | 문자열은 `f64`와 같게 읽고 쓰며 `NaN`은 `NaN`으로 쓴다. 어떤 값도 `==`로 비교하면 자기 자신과 같다. 모든 `NaN`은 서로 같고, 그 밖의 값은 쓰는 문자열이 같을 때 같다(`0`과 `-0`은 다르다). SmartArt 레이아웃 규칙의 `fact="NaN"`을 담은 덱도 자기 자신과 같으므로 덱은 `==`로 비교한다. prop 숫자(`Prop::Number`)와 통합 문서 셀(`CellValue::Number`)의 같음 비교도 같은 규칙을 따른다. 스키마 대응 필드가 `f64`를 그대로 담지 않는지는 모델 시험이 검사한다 |
| 열거형 단순 타입 | 토큰 enum | 변형마다 토큰 하나, 스키마 순서. 읽을 때 모르는 토큰은 `Unknown` 변형에 원래 문자열로 보존하고 읽기 발견 사항(finding)으로 기록한다. 작성한 원문의 `Unknown`은 타입 단계와 모델 검증이 거부한다 |
| 합집합과 제한 단순 타입 | 값 공간(value space)의 타입 | 전환형 스키마는 `50000`과 `50%`, `914400`과 `1in`을 모두 허용한다. 모델은 값만 저장하고, 쓰기는 PowerPoint가 쓰는 정수 형식을 쓴다. 범위와 패턴은 모델 검증이 검사한다 |
| 열거형 멤버가 있는 합집합 | 멤버마다 변형 하나인 enum | 스키마의 멤버 순서로 변형을 두고, 읽기는 텍스트를 받아들이는 첫 멤버로 읽는다. 열거형 멤버는 나열한 토큰만 받는다. 어느 멤버도 받지 않는 텍스트는 `Unknown` 변형에 보존한다. 불리언 멤버는 읽은 표기(`true` 또는 `1`)를 그대로 다시 쓴다 |
| 열거형 항목의 목록 단순 타입 | 토큰 enum의 `Vec` | 항목을 공백 하나로 구분해 쓴다 |
| `r:id`, `r:embed`, `r:link` | 타입 링크 | 대상 노드의 식별자나 자산 식별자를 담는다. 관계(relationship) ID는 모델에 없고, 쓰기 단계가 관계를 만들어 ID를 매긴다 |
| `a:extLst`, `p:extLst` | 확장 필드와 보존 슬롯 | 등급이 모델링인 확장 URI는 타입 필드로 읽고, 나머지 `ext`는 보존 조각으로 둔다 |
| `mc:AlternateContent`, `xsd:any` | 보존 슬롯 | 「모르는 XML의 보존」 |

### 예: 슬라이드의 제목 개체 틀

```xml
<p:sp>
  <p:nvSpPr>
    <p:cNvPr id="2" name="Title 1"/>
    <p:cNvSpPr><a:spLocks noGrp="1"/></p:cNvSpPr>
    <p:nvPr><p:ph type="title"/></p:nvPr>
  </p:nvSpPr>
  <p:spPr/>
  <p:txBody>
    <a:bodyPr/>
    <a:lstStyle/>
    <a:p><a:r><a:rPr lang="ko-KR"/><a:t>분기 실적</a:t></a:r></a:p>
  </p:txBody>
</p:sp>
```

```rust
#[ooxml(ct = "p:CT_Shape")]
pub struct Shape {
    #[ooxml(attr = "useBgFill")]
    pub use_bg_fill: Option<bool>,
    #[ooxml(child = "p:nvSpPr", required)]
    pub nv_sp_pr: Option<Box<ShapeNonVisual>>,     // name, descr, hidden, locks, ph, hyperlinks
    #[ooxml(child = "p:spPr", required)]
    pub sp_pr: Option<Box<a::ShapeProperties>>,    // xfrm, geometry, fill, line, effects, 3D
    #[ooxml(child = "p:style")]
    pub style: Option<Box<a::ShapeStyle>>,         // lnRef, fillRef, effectRef, fontRef
    #[ooxml(child = "p:txBody")]
    pub tx_body: Option<Box<a::TextBody>>,
    #[ooxml(child = "p:extLst")]
    pub ext_lst: Option<Box<ExtensionListModify>>, // typed known URIs
    #[ooxml(unknown)]
    pub unknown: Unknown,                          // opaque fragments and child order
}
```

`p:spPr`이 비어 있으므로 `sp_pr`의 `xfrm`은 `None`이고, 위치와 크기는 짝이 되는 슬라이드
레이아웃 개체 틀(placeholder)의 적용 값이다. `p:cNvPr@id`의 `2`는 가져온 덱이면 식별자의 경로
성분으로 쓰고, 작성한 덱이면 쓰기 단계가 매긴다.

### 예: 텍스트 구간

```xml
<a:r>
  <a:rPr lang="en-US" sz="2400" b="1">
    <a:solidFill><a:schemeClr val="accent1"><a:lumMod val="75000"/></a:schemeClr></a:solidFill>
    <a:latin typeface="+mj-lt"/>
  </a:rPr>
  <a:t>Q3</a:t>
</a:r>
```

```rust
#[ooxml(ct = "a:CT_RegularTextRun")]
pub struct RegularTextRun {
    #[ooxml(child = "a:rPr")]
    pub r_pr: Option<Box<TextCharacterProperties>>, // every field is Option
    #[ooxml(child = "a:t", simple, required)]
    pub t: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

// TextCharacterProperties { lang: Some("en-US"), sz: Some(FontSize(2400)), b: Some(true),
//   choice: Some(SolidFill(SolidColorFillProperties { choice: Some(SchemeClr(SchemeColor {
//     val: Some(SchemeColorVal::Accent1),
//     choice: vec![LumMod(Percentage { val: Some(Percent(75000)), .. })], .. })), .. })),
//   latin: Some(TextFont { typeface: Some("+mj-lt"), .. }), .. }
```

테마 색(`accent1`)과 테마 글꼴(`+mj-lt`)은 참조 그대로 저장한다. 해석은 상속 단계가 노드가 속한
마스터의 테마로 한다. 그래서 테마를 바꾸면 이 텍스트 구간의 적용 값도 바뀌고, 쓰기 결과에는 참조가
남아 PowerPoint에서도 테마를 따른다.

### 예: 막대 차트의 계열

```xml
<c:ser>
  <c:idx val="0"/><c:order val="0"/>
  <c:tx><c:strRef><c:f>Sheet1!$B$1</c:f>
    <c:strCache><c:ptCount val="1"/><c:pt idx="0"><c:v>매출</c:v></c:pt></c:strCache>
  </c:strRef></c:tx>
  <c:cat><c:strRef><c:f>Sheet1!$A$2:$A$4</c:f><c:strCache>...</c:strCache></c:strRef></c:cat>
  <c:val><c:numRef><c:f>Sheet1!$B$2:$B$4</c:f><c:numCache>...</c:numCache></c:numRef></c:val>
</c:ser>
```

```rust
#[ooxml(ct = "c:CT_BarSer")]
pub struct BarSer {
    #[ooxml(child = "c:idx", required)]
    pub idx: Option<Box<UnsignedInt>>,
    #[ooxml(child = "c:order", required)]
    pub order: Option<Box<UnsignedInt>>,
    #[ooxml(child = "c:tx")]
    pub tx: Option<Box<SerTx>>,
    #[ooxml(child = "c:spPr")]
    pub sp_pr: Option<Box<a::ChartShapeProperties>>,
    #[ooxml(child = "c:invertIfNegative")]
    pub invert_if_negative: Option<Box<Boolean>>,
    #[ooxml(child = "c:pictureOptions")]
    pub picture_options: Option<Box<PictureOptions>>,
    #[ooxml(child = "c:dPt")]
    pub d_pt: Vec<DPt>,
    #[ooxml(child = "c:dLbls")]
    pub d_lbls: Option<Box<DLbls>>,
    #[ooxml(child = "c:trendline")]
    pub trendline: Vec<Trendline>,
    #[ooxml(child = "c:errBars")]
    pub err_bars: Option<Box<ErrBars>>,
    #[ooxml(child = "c:cat")]
    pub cat: Option<Box<AxDataSource>>,
    #[ooxml(child = "c:val")]
    pub val: Option<Box<NumDataSource>>,
    #[ooxml(child = "c:shape")]
    pub shape: Option<Box<Shape>>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<BarSerExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[ooxml(ct = "c:CT_NumDataSource")]
pub struct NumDataSource {
    #[ooxml(choice, required)]
    pub choice: Option<NumDataSourceChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

pub enum NumDataSourceChoiceChoice {
    #[ooxml(child = "c:numRef")]
    NumRef(Box<NumRef>), // f: Option<String>, num_cache: Option<Box<NumData>>
    #[ooxml(child = "c:numLit")]
    NumLit(Box<NumData>),
}
```

차트 스키마는 `c:ser`를 차트 종류마다 다른 복합 타입으로 선언한다. 스키마 대응은 선언 단위이므로
`BarSer`, `LineSer`, `PieSer`처럼 선언마다 타입이 따로 있고, 공통 필드는 같은 값 타입을 쓴다.
셀 범위 수식 `c:f`는 문자열로 저장한다. 작성한 덱의 내장 통합 문서는 쓰기 단계가 차트의 참조와
캐시로 만들므로 참조한 범위가 모두 통합 문서 안에 있다. 가져온 차트는 보존한 통합 문서 안에
범위가 있는지 쓰기 단계가 검사한다.

## 패키지 구성

```
Presentation                      ppt/presentation.xml
├─ properties                     presProps, viewProps, docProps (core, app, custom), customXml, tags
├─ masters[]                      ppt/slideMasters/*, each owning its theme
│  └─ layouts[]                   ppt/slideLayouts/*, each owned by exactly one master
├─ slides[]                       ppt/slides/*: layout link, notes, comments
├─ charts[], extended_charts[]    ppt/charts/*, each owned by the graphic frame that shows it
├─ notes_master, handout_master   each owning its theme
├─ sections[], custom_shows[]
├─ table_styles                   ppt/tableStyles.xml
├─ comment_authors                legacy and modern
├─ embedded_fonts
└─ assets                         media, images, fonts, embedded packages, keyed by content hash
```

- 소유자는 하나다. 슬라이드 레이아웃은 한 마스터에 속하고, 차트 파트와 SmartArt 파트는 각 파트를
  참조하는 그래픽 프레임 도형에 속한다. 여러 곳이 쓰는 바이트는 자산 저장소에 한 벌만 둔다.
- 작성한 덱의 파트 이름은 쓰기 단계가 문서 순서로 정한다(`ppt/slides/slide1.xml`부터). 가져온
  덱의 파트는 원래 이름을 유지한다. 그래서 코퍼스 왕복(round trip)은 파트를 이름으로 짝지어
  비교한다.

### 읽기 한도

`typeslides_pptx::read_with`와 `clipboard::read_clip_with`는 호출자가 지정한 `ReadLimits` 안에서만
압축을 푼다. `read`, `read_clip`, 가져오기(`ImportOptions::limits`), `typeslides import` · `typeslides check` ·
`typeslides render`는 기본값을 쓴다. 한도를 넘는 패키지는 `PptxError::Limit`(클립보드 조각은
`ClipError::Limit`)으로 거부하고, 오류 메시지에 넘은 한도와 파트 이름을 적는다.

- 패키지 자체의 크기가 입력 한도(`input_bytes`)를 넘으면 아무것도 읽기 전에 `Limit::InputBytes`로
  거부한다. 패키지를 메모리에 두고 읽으면 입력 크기만큼 메모리를 쓰고, 파일에서 읽으면
  (`read_deferred`) 입력 크기와 상관없이 쓴다.
- ZIP 리더는 아카이브가 패키지의 첫 바이트에서 시작한다고 보고 읽는다(zip의
  `ArchiveOffset::Known(0)`). PowerPoint가 쓰는 PPTX는 모두 그렇다. 리더가 디렉터리 위치를 찾으려고
  패키지 전체에서 서명을 검색하지 않으므로, 여는 데 드는 시간과 메모리는 패키지 크기에 비례하지 않는다.
  앞에 다른 바이트가 붙은 패키지와 끝 레코드에 디렉터리 위치를 잘못 적은 패키지는 열지 않는다.
- 파트 머리글에 적힌 크기가 한도를 넘으면 압축을 풀기 전에 거부한다. 머리글이 크기를 줄여 적은
  파트도 한도보다 1바이트 넘게 풀지 않는다. 그래서 압축 폭탄이 쓰는 메모리와 시간은 한도에 비례한다.
- XML 파트(`.xml` · `.rels` · `.vml`)는 모델로 파싱하므로, 파트 한도보다 작은 XML 파트 한도와 패키지의
  XML 파트를 모두 합한 크기의 한도(`total_xml_bytes`)를 따로 둔다. 짧게 쓴 요소와 속성도 모델의 메모리는 긴
  것과 비슷하게 차지하므로, 요소 하나를 20바이트(`ELEMENT_BYTES`), 속성 하나를 10바이트(`ATTRIBUTE_BYTES`)로
  센 합이 파트의 바이트보다 크면 그 값을 파트의 크기로 센다(`xml_weight`). 요소와 속성은 모델을 읽는 것과 같은
  파서로 센다. 코퍼스의 덱은 많아야 바이트의 1.15배로 센다. 파싱한 모델은 XML 크기의 몇 배를
  차지한다. 코퍼스에서 XML이 많은 덱 세 개를 읽으면 읽은 패키지가 XML 바이트의 7.3~9.2배를 차지하고,
  뷰어가 가져와 빌드까지 마치면 최대 메모리가 XML 바이트의 약 97배로 늘어난다. XML이 가장 많은
  `feature-deck.pptx`와 `shapecrawler/003-chart.pptx`의 최대 상주 메모리 차이로 잰 135배에, 증분
  빌드(`Memo`)가 보관하는 트리가 하위 트리를 공유하면서 할당 최댓값이 181.8 MB에서 130.0 MB로 준
  비율을 곱한 값이다. 노드의 자식 목록(`Children`)은 사본끼리 공유하고 바꿀 때만 복사하므로, 평가한
  트리와 다음 빌드를 위해 남기는 트리(루트의 손자 노드, 그 확장, 슬라이드별 노드)가 하위 트리를
  한 벌씩만 둔다. XML 파트 하나가 한도를 넘으면
  `Limit::XmlPartBytes`로, XML 파트를 합한 크기가 한도를 넘으면 그 파트에서 `Limit::TotalXmlBytes`로
  거부한다. 클립보드 조각과 내장 통합 문서도 같은 합계로 제한한다.
- ZIP 리더(zip 크레이트)는 파일 끝 64 KiB 안에서 중앙 디렉터리 끝 레코드의 서명을 찾고, 그 레코드가
  가리키는 디렉터리를 파싱할 수 있을 때까지 서명을 하나씩 시도한다. 시도할 때마다 디렉터리를 처음부터
  다시 파싱하므로, 서명 수천 개를 담은 1.8 MB 패키지 하나를 여는 데 메모리가 5 GB 든다. 그래서 디렉터리를
  읽기 전에 리더가 찾는 범위의 서명을 세고, 끝 레코드 한도(`end_records`)를 넘으면 `Limit::EndRecords`로
  거부한다. 서명을 셀 뿐 레코드를 고르지 않으므로, 어떤 레코드를 쓸지는 리더가 정한다. 한도를 넘는
  패키지는 끝 레코드를 하나도 시도하지 않고 거부한다.
- 디렉터리를 파싱하기 전에 리더가 시도할 수 있는 끝 레코드를 모두 읽는다(ZIP64 레코드를 가리키는
  레코드는 그 ZIP64 레코드까지). 레코드에 적힌 항목 수가 항목 한도를 넘으면 `Limit::Entries`로, 레코드가
  가리키는 디렉터리 시작 위치부터 패키지 끝까지가 디렉터리 한도(`directory_bytes`)를 넘으면
  `Limit::DirectoryBytes`로 거부한다. 리더는 디렉터리를 그 위치부터 적힌 항목 수만큼 읽으므로, 파싱에
  드는 메모리는 패키지가 아니라 디렉터리 크기에 비례한다. 끝 레코드 8개가 이름이 64,000바이트인 항목
  64개의 디렉터리(4 MiB)를 가리키면 디렉터리의 2.0배를 쓴다. 리더는 고른 디렉터리의 이름만 보관하고,
  실패한 시도에서는 머리글의 고정 필드만 남긴다. 항목 65,534개의 디렉터리(3.46 MB)를 끝 레코드 8개가
  가리키면 48 MB를 쓴다. 그래서 디렉터리 하나를 파싱하는 메모리는 많아야 디렉터리 한도의 2배에 48 MB를
  더한 만큼이다.
- 항목 수는 리더가 중앙 디렉터리를 파싱해 센 수(`ZipArchive::len`)로 판정하고, 항목을 하나라도 읽거나
  풀기 전에 거부한다. 끝 레코드가 적은 항목 수는 메모리 크기를 정하지 않는다. zip 9.0.5는 디렉터리
  머리글을 하나씩 파싱해 쌓고, 항목 목록은 실제로 파싱한 머리글 수와 적힌 항목 수 중 작은 값만큼
  할당한다(`read/zip_archive.rs:298`,
  `Vec::with_capacity(chain.entries.len().min(dir_info.number_of_files))`). ZIP64 끝 레코드는 적은 항목
  수에 머리글 최소 크기(46바이트)를 곱한 값이 디렉터리 시작부터 그 레코드까지의 바이트 수를 넘으면 쓰지
  않는다(`format/find_central_directory.rs:292`). 그래서 항목 40억 개를 적은 1 KiB 미만의 패키지는
  메모리를 64 KiB도 쓰지 않고 실패한다. 디렉터리의 항목 하나는 디렉터리에서 46바이트 이상을
  차지하므로, 디렉터리 파싱에 드는 시간과 메모리는 디렉터리 크기에 비례한다. 항목 한도를 넘는 항목 수를
  적은 끝 레코드는 디렉터리를 파싱하기 전에 거부한다.
- XML 파트 한도는 파트 이름이 아니라 읽는 방법에 적용한다. 관계로 찾아 XML로 읽는 파트는 확장자가 무엇이든
  XML 파트 한도로 제한하고 XML 파트 합계에 더한다(`Entries::xml`). 프레젠테이션 하나를 여러 패키지로 나누어
  읽을 때도 푼 크기를 이어서 합산한다(`unzip_after`).
- 항목 이름의 길이가 한도(`NAME_BYTES`)를 넘으면 파트를 풀기 전에 `Limit::NameBytes`로 거부한다.
- 이진 프레젠테이션(`.ppt`)의 변환은 패키지를 다 만들 때까지 결과를 메모리에 둔다. 읽은 슬라이드와 마스터, 그림,
  포함 개체, 새 형식 사본, 만든 XML의 크기를 모두 합산하고, 합계가 `loaded_bytes`에 파일 길이를 더한 값(많아야
  `total_bytes`)을 넘으면 `Limit::TotalBytes`로 거부한다(`binary/held.rs`). 읽거나 압축을 풀기 전에 남은 양을
  확인하고, 결과를 얻지 못한 작업이 쓴 바이트도 합산한다. 같은 그림과 같은 주소는 처음 만든 파트와 관계를 다시
  쓴다. 파일에 적힌 이름 · 주소 · 설명은 UTF-16 코드 단위 32,767개까지만 읽는다.
- 손상된 패키지를 복구할 때는 패키지에 있는 파트와 복구하면서 쓰는 파트를 모든 단계에 걸쳐 한 번에
  합산하고(`repair_held.rs`), 읽을 때와 같은 한도로 거부한다. 파트를 다시 쓰면 이전 크기를 합계에서 뺀다. 이진
  파트까지 메모리에 두는 복구는 변환처럼 `loaded_bytes`에 파일 길이를 더한 값까지만 담는다.
- 관계 파트(`.rels`)는 압축을 푼 뒤 `Relationship` 요소를 세고, 한도를 넘는 순간 거부한다. 관계의 대상은 원본
  파트의 폴더 이름을 앞에 붙인 파트 이름으로 바꾸어 보관하므로, 관계 파트 하나에서 이렇게 만드는 이름은
  모두 합해 16 MiB까지만 만든다. 파트의 관계를 XML이 처음 가리키는 순서로 정렬한 뒤, XML이 관계를 가리킬 때마다
  목록의 처음부터 그 관계까지 지나는 관계의 수를 더한다. 합이 `LOOKUP_STEPS`를 넘는 파트의 관계는 읽지 않는다. 슬라이드를
  그리거나 비교할 때 관계를 찾는 시간도 이 합에 비례한다.
- 덱이 패키지의 파트를 되풀이해 읽으면 같은 XML을 여러 번 보관한다. 처음 읽은 뒤에 다시 읽는 XML, 보존하는 파트의
  이름, 관계의 대상에 붙인 폴더 이름을 모두 합해 `AGAIN_BYTES`까지 보관하고, 넘으면 덱을 열지 않고 읽기 오류로
  처리한다. 그래서 덱이 보관하는 XML은 많아야 XML 파트를 모두 합한 크기 한도의 두 배다.
- 모든 XML 파트는 리더 하나(`typecore_ooxml::Reader`)로 읽고, 열려 있는 요소의 수를 제한한다. 요소의
  중첩 깊이는 `MAX_DEPTH`, 같은 복합 형식인 요소의 중첩(그룹 안의 그룹, 시간 노드 안의 시간 노드, 수식 인수
  안의 인수)은 `MAX_NESTED`, 한 위치에서 유효한 네임스페이스 선언은 `MAX_DECLARATIONS`까지다. 한도를 넘는
  파트는 문법이 틀린 파트처럼 읽기 오류로 처리한다. 읽은 트리를 쓰고, 복사하고, 비교하고, 해제하고,
  컴포넌트로 바꾸고, 그리는 함수는 요소의 중첩마다 한 단계씩 재귀하므로, 이 한도로 재귀 깊이도 제한된다.
  릴리스 빌드에서는 한도까지 중첩한 슬라이드를 1 MiB 스택으로 가져오고, 그리고, 다시 쓸 수 있다.
  1 MiB는 웹 뷰어의 스택 크기이고, 데스크톱의 문서 스레드와 그리기 스레드는 2 MiB다.
- 모델에 없는 요소는 원문 그대로 보관하고, 바깥 요소에서 선언한 네임스페이스를 보관한 원문에 다시 적는다. 다시
  적는 선언이 파트 하나에서 그 파트 크기의 16배를 넘으면 읽기 오류로 처리한다.
- 차트의 내장 통합 문서는 그 자체가 ZIP이므로, 범위 검사(`check_with` · `assemble_with`, 가져오기는
  `ImportOptions::limits`)도 호출자가 지정한 한도 안에서 읽는다. 통합 문서에서 읽는 파트를 모두 합한
  크기를 패키지 전체 한도로 제한하고, 여러 시트가 가리키는 시트 파트는 한 번만 푼다.

기본값은 `testing`의 PPTX 183개(암호로 보호한 2개 제외)에서 잰 최댓값에 여유를 두어 정한다. 코퍼스에는
동영상을 담은 덱이 없으므로, 크기 한도는 코퍼스 최댓값이 아니라 전체 길이 동영상을 담은 덱을 기준으로
정한다.

| 한도 | 기본값 | 코퍼스 최댓값 | 여유 |
| --- | --- | --- | --- |
| 패키지 자체의 크기(`input_bytes`) | 4 GiB | 1,735,753바이트(`shapecrawler/autoshape-case008_text-frame.pptx`) | 패키지 전체 한도의 2배. 메모리에 두고 읽으면 입력만큼, 파일에서 읽으면 입력 크기와 상관없이 메모리를 쓴다 |
| 파트 하나를 푼 크기(`part_bytes`) | 1 GiB | 1,560,541바이트(`shapecrawler/009_table.pptx`의 그림) | 약 690배. 전체 길이 동영상 한 편을 담은 파트를 읽을 수 있다 |
| 패키지 전체를 푼 크기(`total_bytes`) | 2 GiB | 2,760,002바이트(`shapecrawler/autoshape-case006_field.pptx`) | 약 780배. 그런 동영상 두 편을 담은 패키지를 읽을 수 있다 |
| 통째로 불러오는 파트 하나(`loaded_part_bytes`) | 1 GiB | 1,560,541바이트(`shapecrawler/009_table.pptx`의 그림) | 파트 한도와 같다. 이진 파트를 패키지에 둔 채 읽은 덱에서 그림·글꼴·미리 보기처럼 통째로 불러오는 파트에 적용하고, 읽을 때 구한 길이로 풀기 전에 거부한다. 패키지에서 재생하는 동영상은 파트 한도만 따른다 |
| 불러온 파일을 모두 합한 크기(`loaded_bytes`) | 2 GiB | 2,760,002바이트(`shapecrawler/autoshape-case006_field.pptx`) | 패키지 전체 한도와 같다. 파트를 불러오기 전에 가장 오래전에 읽은 파일부터 해제해 자리를 만들고, 해제할 수 없는 파일 옆에 들어가지 않으면 거부한다 |
| XML 파트 하나를 푼 크기(`xml_part_bytes`) | 16 MiB | 646,756바이트(`zenodo/4443968-Figure-e1-2.pptx`의 `ppt/slides/slide2.xml`) | 약 25배 |
| XML 파트를 모두 합한 크기(`total_xml_bytes`) | 32 MiB | 1,460,248바이트(`feature-deck.pptx`) | 약 22배. 뷰어에서 열면 약 97배인 3.3 GB 안팎이다 |
| 디렉터리 시작부터 패키지 끝까지(`directory_bytes`) | 64 MiB | 51,389바이트(`feature-deck.pptx`, 항목 691개) | 약 1,300배. 항목 한도만큼의 항목이 저마다 긴 이름을 가져도 담는다 |
| 끝 레코드 서명 수(`end_records`) | 8 | 3(`shapecrawler/084-charts.pptx` · `025_chart.pptx`) | 약 2.7배. 압축하지 않고 저장한 내장 통합 문서가 패키지 끝 가까이 있을 때마다 하나씩 늘어난다 |
| 항목 수(`entries`) | 65,535 | 691(`feature-deck.pptx`) | 약 95배. ZIP64 레코드 없이 ZIP 하나가 담을 수 있는 최대 항목 수다 |
| 관계 파트 하나의 관계 수(`relationships`) | 65,535 | 209(`feature-deck.pptx`의 `ppt/_rels/presentation.xml.rels`) | 약 310배. 항목 수 한도와 같다 |
| 파트 하나의 관계를 모두 찾을 때 지나는 관계 수(`LOOKUP_STEPS`) | 536,870,912 | 21,736(`feature-deck.pptx`의 `ppt/presentation.xml`) | 약 24,000배. 그림 32,768개를 담은 슬라이드가 그림마다 관계 하나를 한 번씩 가리킬 때의 수다 |
| 다시 읽은 XML과 파트의 이름(`AGAIN_BYTES`) | 32 MiB | - | XML 파트를 모두 합한 크기의 한도와 같다 |
| 패키지의 서명이 관계 변환으로 읽는 관계 파트(`TRANSFORMED_BYTES`) | 64 MiB | 7,887바이트(`hello-world-signed.pptx`) | 약 8,500배. 넘은 뒤에 확인하는 관계 파트는 서명한 내용과 다른 파트로 판정한다 |
| 차트의 내장 통합 문서를 확인할 때 읽는 XML(`WORKBOOKS_XML_BYTES`) | 256 MiB | - | 통합 문서 하나에 허용하는 XML 한도의 8배. 넘으면 남은 통합 문서를 확인하지 않고 그 이유를 진단에 적는다 |
| 항목 이름의 길이(`NAME_BYTES`) | 4,096바이트 | 60바이트 | 약 68배 |
| 요소의 중첩 깊이(`MAX_DEPTH`) | 256 | 24 | 약 10배. Windows의 XML 리더인 XmlLite의 기본값(`MaxElementDepth`)과 같다 |
| 같은 복합 형식인 요소의 중첩(`MAX_NESTED`) | 64 | 6(시간 노드) | 약 10배 |
| 한 위치에서 유효한 네임스페이스 선언 수(`MAX_DECLARATIONS`) | 128 | 17 | 약 7.5배 |

### 그리기 한도

파일에 한 번 적힌 내용도 여러 요소가 가리키면 그릴 때마다 다시 읽거나 복사해야 하고, 파일에 적힌 크기 값
하나 때문에 큰 메모리를 할당할 수도 있다. 그래서 그리기의 한도는 만들 양을 기준으로 정하고, 만들기 전에 센다.

- 쪽 하나는 종류마다 한도 하나를 나누어 쓴다. 그리는 순서대로 쓰고, 오류로 끝난 작업의 양도 센다. 캐시에 있는
  결과를 쓸 때도 새로 만들 때와 같은 양을 세므로, 편집한 쪽과 처음부터 다시 그린 쪽이 같다.
- 한도를 넘은 부분은 그릴 수 있는 데까지 그리거나 빼고, 뺀 사실을 요소마다 보고한다. 쪽의 나머지 요소는 모두 그린다.
- 한도는 코퍼스의 최댓값보다 5배 이상 크게 정한다.

읽지 못하거나 한도를 넘은 그림은 PowerPoint 16.114처럼 흰 상자로 그리고 그리지 못한 그림으로 보고한다. 그림
파일은 머리글에 적힌 크기만큼 센 다음 디코딩하고, 디코더가 읽은 크기가 머리글보다 크면 거부한다. 쪽의 그림 수가 많아 남은
픽셀이 줄어들면 뒤에 그리는 그림은 남은 양의 8분의 1에 맞춰 각 변을 반씩 줄여 디코딩한다. SVG 그림은 그리기 전에 문서를
한 번 훑어 `usvg`가 참조를 따라가며 읽을 양을 센다. 요소의 중첩 깊이는 XML로 읽기 전에 확인한다. 단계 하나는 읽는
마크업 약 1바이트에 해당하고, 같은 SVG를 다시 그릴 때마다 읽을 때와 같은 단계를 더한다.

| 한도 | 값 | 코퍼스 최댓값 | 여유 |
| --- | --- | --- | --- |
| 그림 하나에 적힌 픽셀 수(`MAX_READ_PIXELS`) | 536,870,912 | 6,750,000(3000×2250) | 약 79배. 이보다 큰 그림은 형식과 관계없이 거부한다 |
| 한 쪽의 그림에 적힌 픽셀 수의 합(`PictureWork`) | 4,294,967,296 | 6,846,704 | 약 627배. 12,582,912픽셀 그림 341개. GIF의 첫 프레임이나 TIFF의 스트립과 타일이 그림보다 크면 그 크기로 센다 |
| 한 쪽의 그림이 디코딩한 뒤 차지하는 픽셀 수의 합 | 201,326,592 | 6,846,704 | 약 29배. 메모리로는 768 MiB다. 12,582,912픽셀 그림 9개까지 줄이지 않고 그린다 |
| SVG 하나를 읽는 단계 수(`STEPS`) | 67,108,864 | 1,709바이트 | 문서의 크기가 단계 수의 하한이다 |
| 한 쪽의 SVG를 읽고 다시 그리는 단계 수의 합 | 268,435,456 | - | SVG 하나에 허용하는 단계 수의 4배 |
| SVG 요소의 중첩 깊이(`MAX_DEPTH`) | 64 | 2 | 32배. 참조한 요소는 참조하는 요소의 안쪽에 있는 것으로 센다 |
| SVG 요소 하나의 속성 수 | 256 | 10 | 약 25배 |
| SVG 문서의 네임스페이스 접두사 수 | 32 | 2 | 16배 |
| SVG 문서의 엔터티가 나타내는 바이트 | 4 MiB | - | 그리기 프로그램은 네임스페이스마다 엔터티 하나를 쓴다. 다른 엔터티나 요소가 든 엔터티가 있으면 거부한다 |
| SVG 필터의 잡음 옥타브 수(`MAX_OCTAVES`) · 합성곱 행렬의 항 수(`MAX_KERNEL`) | 16 · 1,024 | - | 옥타브는 16개까지만 계산하고, 행렬이 더 큰 SVG는 거부한다. 16번째 옥타브의 진폭은 첫째의 32,768분의 1이다 |
| 메타파일 하나의 레코드가 그리는 바이트(`WORK`) | 256 MiB | 1,129,528바이트(EMF 파일의 크기) | 약 237배 |
| TIFF의 스트립과 타일을 푼 바이트의 합 | 4 GiB | - | 16비트 RGBA로 담은 가장 큰 그림의 크기다. 스트립이나 타일마다 16 KiB를 더한다 |
| PDF 한 쪽에서 픽셀로 그리는 필터 그룹의 픽셀 수의 합 | 536,870,912 | - | 1280×720 쪽 전체를 2배로 그린 그룹 145개. 남은 양이 줄어들면 배율을 낮춘다 |
| 내보낸 SVG에서 같은 SVG 그림을 다시 쓰는 바이트 | 64 MiB | - | 넘으면 흰 상자로 쓴다 |

문서에 포함된 글꼴은 문서의 다른 내용처럼 신뢰하지 않는 입력이므로, 조판기와 그리기가 읽기 전에 파일마다 한 번
검사한다. 크기가 작은 파일도 합성 글리프와 CFF 서브루틴, 조회 목록이 같은 데이터를 여러 번 가리키면 읽을 양이
파일 크기와 무관하게 커진다. 한도를 넘은 글꼴은 등록하지 않고 읽지 못한 글꼴로 보고하며, 글자는 대체 글꼴로 그린다. 컴퓨터에
설치된 글꼴과 앱의 글꼴은 검사하지 않는다. 아래 표의 「설치된 글꼴」은 Office를 설치한 macOS의 글꼴 파일 712개다.

| 한도 | 값 | 최댓값 | 여유 |
| --- | --- | --- | --- |
| 문서에 포함된 글꼴의 압축을 푼 크기의 합 | 256 MiB | 735,646바이트(코퍼스의 글꼴 파트 4개, 압축한 크기) | 약 365배. 압축을 푸는 작업이 푼 크기보다 많으면 작업 8단계를 1바이트로 센다 |
| 문서에 포함된 글꼴이 등록하는 서체의 수 | 4,096 | 4 | 약 1,000배. 글꼴 이름마다 센다 |
| MicroType Express로 압축된 글꼴 하나의 크기 | 64 MiB | 약 35 MiB(설치된 트루타입 글꼴) | 약 1.8배. 포함된 글꼴의 크기는 코퍼스에서 218,263바이트 이하다 |
| 글꼴의 표 크기의 합 | 파일 크기의 4배 | 1배 | 표가 서로 겹치지 않는 글꼴은 파일보다 커지지 않는다 |
| 조판 표(GSUB, GPOS) 하나의 조회가 가리키는 하위 표의 수 | 16,384 | 2,488(설치된 글꼴) | 약 6.6배 |
| 글꼴 하나의 모든 글리프를 윤곽선으로 바꾸는 단계 수 | 1,048,576에 파일의 바이트마다 64를 더한 값, 최대 268,435,456 | - | 윤곽선의 점은 파일에서 1바이트 이상을 차지한다 |
| 글리프 하나를 윤곽선으로 바꾸는 단계 수(`OUTLINE_STEPS`) | 262,144 | 65,535(형식의 상한) | 4배. 합성 글리프의 점 수는 16비트로 적는다 |
| 글꼴 모음 하나에서 읽는 글꼴의 수 · `cmap`의 하위 표 수 | 1,024 · 64 | - | 넘은 것은 읽지 않는다 |
| 글꼴 이름 레코드의 수 · 이름 하나의 길이 | 256 · 512바이트 | 71 · 88바이트(설치된 글꼴) | 약 3.6배 · 5.8배 |

## 식별자

모델 요소의 `NodeId`는 출처(provenance)에서 만든 128비트 값이다. 출처 문자열의 FNV-1a 해시 네 개(솔트
0~3)를 이은 값이고, 아래 표의 GUID와 32비트 식별자, 작성한 도형의 `p:cNvPr@id`는 모두 이 값에서
만든다(`typecore_model::ids`).

| 출처 | 경로 성분 |
| --- | --- |
| 작성 원문 | 덱 루트 기준 원문 파일 경로, JSX 요소 경로(컴포넌트 이름과 형제 사이 순번, 명시적 `key`가 있으면 순번 대신 `key`), 함수 컴포넌트를 거친 호출 경로 |
| 가져온 PPTX | 파트 이름과 파트 안의 요소 경로. 도형 단계에서는 형제 순번 대신 `p:cNvPr@id`를 쓰고, 문단과 텍스트 구간은 도형 아래 순번을 쓴다 |

- **마스터와 슬라이드 레이아웃의 키**는 작성 원문에서는 `id` prop이고, 슬라이드는 이 키로
  슬라이드 레이아웃을 가리킨다. 가져온 덱에서는 파트 이름이 키다.
- **슬라이드 레이아웃의 JSX `key`**는 `id`와 별개로 요소 경로의 성분이다. 한 마스터의 두
  슬라이드 레이아웃이 같은 `key`를 쓰면 경로가 같아 편집 명령이 둘 중 어느 쪽을 가리키는지
  정할 수 없으므로 `key-duplicate`로 보고한다. 다른 마스터의 슬라이드 레이아웃은 경로가 달라 같은 `key`를 써도 된다.
- **마스터의 JSX `key`**도 `id`와 별개로 요소 경로의 성분이다. 한 덱의 두 마스터가 같은 `key`를 쓰면
  경로가 같아 편집 명령이 둘 중 어느 쪽을 가리키는지 정할 수 없으므로 `key-duplicate`로 보고한다.
- **개체 틀의 키**는 `type`과 `idx`의 쌍이다. 짝을 찾는 규칙은 「상속」에 있다.
- **PPTX가 요구하는 번호와 GUID**는 모델에 저장하지 않고 쓰기 단계가 결정적으로 만든다. 가져온
  노드는 읽은 값을 유지한다.

| 값 | 쓰기 단계의 결정 방법 |
| --- | --- |
| `p:cNvPr@id` | 파트의 노드가 직접 적은 값(가져온 노드의 값)을 먼저 예약한다. 나머지 노드는 `NodeId`의 앞 32비트를 2~2^31-1로 접은 값을 받고, 그 값이 이미 있으면 비어 있는 다음 값(2^31-1 다음은 2)을 받는다. 그래서 다른 도형을 넣거나 지워도 번호가 바뀌지 않는다. 슬라이드 안에서 유일하다 |
| `p:sldId@id` | 256부터 슬라이드 순서로 매긴다 |
| `p:sldMasterId@id`, `p:sldLayoutId@id` | 2147483648부터 마스터와 슬라이드 레이아웃을 합친 문서 순서로 매긴다. 두 목록을 합쳐 유일하다 |
| `r:id` | 파트마다 관계 대상의 문서 순서로 `rId1`부터 매긴다 |
| GUID(`p14:section@id`, 메모 ID, SmartArt 모델 ID) | 출처 문자열(키, 원문 위치, 항목 경로)의 FNV-1a 해시로 만든다(`typecore_model::ids`) |
| `p14:creationId` | 슬라이드 키의 FNV-1a 해시로 만든다(`typeslides_model::slide_ids`) |
| 요소의 `a16:creationId` | 작성 모듈에서 쓴 슬라이드 도형 트리 요소만 받는다. 슬라이드 키, 요소의 키(키가 없으면 슬라이드 아래의 요소 경로), 같은 키나 경로로 쓴 요소 사이의 순번(라이브러리 호출 하나가 전개한 요소는 호출의 키나 경로를 함께 쓴다)으로 만든 출처 문자열의 `NodeId` GUID다. 그래서 문서 컴포넌트 호출과, 그 디자인이 호출의 키로 그린 요소는 같은 값을 받는다. 가져온 모듈의 요소는 원문이 쓴 값만 쓰고(B 등급 가져오기는 키가 있는 요소의 값을 도형 번호처럼 지운다), 대체 내용의 분기 안 요소는 받지 않는다 |

타이밍의 대상(`p:spTgt@spid`)과 연결선의 연결(`a:stCxn@id`)처럼 번호로 도형을 가리키는 곳은
모델에서 `NodeId` 링크이고, 쓰기 단계가 위 표로 매긴 번호로 바꾼다. 출력 경로에 난수가 없으므로
같은 원문은 같은 GUID를 낸다.

## 단위

모델은 OOXML 단위의 정수를 저장하고 부동소수점 수를 저장하지 않는다.

| 모델 타입 | 단순 타입 | 단위 |
| --- | --- | --- |
| `Emu` (`i64`) | `ST_Coordinate`, `ST_PositiveCoordinate`, `ST_Coordinate32`, `ST_LineWidth` 계열 | 1인치 = 914400, 1포인트 = 12700 |
| `Angle` (`i64`) | `ST_Angle`, `ST_FixedAngle`, `ST_PositiveFixedAngle` | 1/60000도 |
| `Percent` (`i64`) | `ST_Percentage` 계열 | 1/1000퍼센트(100000 = 100%) |
| `FontSize` (`i64`) | `ST_TextFontSize` | 1/100포인트 |
| `TextPoint` (`i64`) | `ST_TextPoint`(`a:rPr@spc`) | 1/100포인트 |
| `i64` | `ST_TextSpacingPoint`(`a:spcPts`), `ST_TextNonNegativePoint`(`a:rPr@kern`) | 1/100포인트. 정수만 받고 단위 표기(`12pt`)는 거부한다 |

- 작성 단위(`pt`, `cm`, `mm`, `in`, 96dpi 기준 `px`, `%`, `deg`)는 registry가 모델 단위로 바꾼다.
  `pt`(×12700), `in`(×914400), `cm`(×360000), `mm`(×36000), `px`(×9525)는 정수 배율이다. 소수
  입력처럼 결과가 정수가 아니면 가장 가까운 정수로 반올림하고, 정확히 중간이면 짝수 쪽을 고른다.
- 배치는 EMU 단위로 계산한다. 잎 노드의 측정 크기는 다음 정수 EMU로 올려 넘기므로 상자가 측정한
  크기보다 작아지지 않는다. 텍스트의 자연 너비는 각 줄을 담는 가장 좁은 글자 폭 격자 열에 1 EMU를
  더한 값이라, 배치 결과를 EMU로 반올림해도 줄바꿈 위치가 그대로다. PowerPoint는 줄 너비(1/8포인트
  격자에 맞춘 글자 폭의 합)보다 반 EMU라도 좁은 상자에서 줄을 바꾸고, 줄 너비를 다음 정수 EMU로
  올린 너비부터 한 줄로 둔다(`testing/powerpoint-probes/text-fit`).
- taffy의 `f32` 배치 결과도 같은 규칙으로 EMU 정수가 된다. 배치는 사칙연산과 제곱근만 쓰므로
  네이티브와 wasm의 결과가 같고, 결정성 시험이 네이티브와 wasm에서 같은 모델을 내는지 검사한다.

## 상속: 작성 값과 적용 값

**모델은 작성 값(authored value)만 저장한다.** 상속 가능한 속성은 모두 `Option`이고, `None`은
「이 노드는 이 속성을 정하지 않는다」는 뜻이다. 쓰기 단계는 작성 값만 쓰므로, 내보낸 PPTX에서도
슬라이드가 슬라이드 레이아웃과 마스터를 상속한다. PowerPoint에서 마스터를 고치면 슬라이드가
따라 바뀐다.

**적용 값(effective value)은 해석 단계가 따로 계산한다.** `typeslides-model`의 해석 모듈이 작성
값과 아래 탐색 순서로 적용 값을 계산하고, 배치, 텍스트 측정, 렌더, 에이전트용 배치 정보는 적용
값을 읽는다. 해석 결과는 값과 함께 그 값을 정한 노드와 단계를 돌려준다. 편집기는 이 정보로
「슬라이드 레이아웃 『제목 및 내용』에서 상속」처럼 출처를 표시한다. 해석은 모델을 고쳐 쓰지
않으므로, 같은 모델에서 작성 값과 적용 값을 언제든 함께 읽을 수 있다.

`typeslides-session`은 적용 값을 노드별로 캐시한다. 작성 값이 바뀌면 그 노드와 그 노드를 상속하는
노드의 항목을 무효화한다. 캐시는 배치 중이거나 화면에 표시 중인 슬라이드의 노드만 보유하고,
슬라이드가 둘 다에서 빠지면 해제한다. 같은 편집을 K번 반복해도 캐시 항목 수가 일정한지 시험한다.

| 속성 | 탐색 순서(앞이 우선) |
| --- | --- |
| 위치와 크기(`a:xfrm`) | 슬라이드 개체 틀 → 짝 슬라이드 레이아웃 개체 틀 → 짝 마스터 개체 틀. 개체 틀이 아닌 도형은 상속하지 않는다 |
| 도형 속성(`p:spPr`의 기하, 채우기, 선, 효과) | 도형 → 짝 슬라이드 레이아웃 개체 틀 → 짝 마스터 개체 틀 → `p:style` 참조가 가리키는 테마 서식 목록 |
| 본문 속성(`a:bodyPr`) | 속성마다 따로: 도형 → 짝 슬라이드 레이아웃 개체 틀 → 짝 마스터 개체 틀 → XSD 기본값 |
| 문단 속성 | `a:pPr` → 도형 자신의 목록 스타일(`a:lstStyle`)에서 문단 수준의 `a:lvlNpPr` → 짝 슬라이드 레이아웃 개체 틀의 목록 스타일 → 짝 마스터 개체 틀의 목록 스타일 → 마스터 텍스트 스타일 → 프레젠테이션 기본 텍스트 스타일(`p:defaultTextStyle`, 슬라이드의 제목 계열과 본문 계열 개체 틀에는 없다). 목록 스타일의 `a:defPPr`는 어느 단계에서도 적용하지 않는다. 도형과 개체 틀의 목록 스타일, 마스터의 제목 스타일과 기타 스타일, 프레젠테이션 기본 텍스트 스타일에서 측정했고, 측정하지 않은 슬라이드 레이아웃 개체 틀의 목록 스타일도 같게 처리한다(`testing/powerpoint-probes/list-style-default`) |
| 글자 속성 | `a:rPr` → 문단 속성과 같은 순서로 각 단계 `a:lvlNpPr`의 `a:defRPr`. `p:style`의 `fontRef`가 정한 글꼴과 색은 슬라이드 레이아웃과 마스터 목록 스타일보다 우선한다 |
| 마스터 텍스트 스타일 선택 | 제목 계열 개체 틀(`title`, `ctrTitle`)은 `p:titleStyle`, 본문 계열 개체 틀은 `p:bodyStyle`, 개체 틀이 아닌 도형과 표 셀은 `p:otherStyle`. 슬라이드 마스터에 스타일이 없으면 PowerPoint 기본 스타일을 적용한다. `p:bodyStyle`이 없으면 수준 1~9가 28·24·20·18 pt(4수준부터 18 pt), 글머리 기호 `•`(Arial), 왼쪽 여백 18 + 36·(n − 1) pt에 내어쓰기 18 pt, 앞 간격 10 pt(1수준)·5 pt, 줄 간격 90 %이고 라틴 단어를 글자 단위로 나눈다. `p:titleStyle`이 없으면 44 pt, 줄 간격 90 %, 글머리 기호 없음이다. 이 둘은 마스터 텍스트 스타일 자리에 서서 프레젠테이션 기본 텍스트 스타일보다 우선한다. `p:otherStyle`이 없으면 프레젠테이션 기본 텍스트 스타일 아래에서 수준 n의 왼쪽 여백을 36·(n − 1) pt로 둔다. 마스터에 스타일 요소가 있으면 일부 수준만 적었거나 비어 있어도(`<p:bodyStyle/>`) 그 스타일이 전부이고, 적지 않은 수준과 속성은 기본 스타일도 프레젠테이션 기본 텍스트 스타일도 받지 않는다. 내용이 없는 `<p:txStyles/>`는 스타일이 없는 마스터와 같다. 슬라이드 마스터 아래의 제목 계열과 본문 계열 개체 틀은 프레젠테이션 기본 텍스트 스타일을 받지 않는다(PowerPoint 16.114에서 측정). 제목과 본문 스타일은 PowerPoint가 손상된 마스터를 복구할 때 쓰는 스타일과 같다 |
| 표 셀의 텍스트 | 개체 틀 단계가 없다: 셀 텍스트 → 표 스타일의 셀 텍스트 서식(`a:tcTxStyle`) → `p:otherStyle` → `p:defaultTextStyle` |
| 테마 글꼴과 테마 색 | 노드가 속한 마스터의 테마. 슬라이드 레이아웃이나 슬라이드에 테마 재정의(`a:themeOverride`)가 있으면 테마 재정의가 먼저다 |
| 색 대응 | 슬라이드 `p:clrMapOvr` → 슬라이드 레이아웃 `p:clrMapOvr` → 마스터 `p:clrMap`. 발표자 노트와 유인물은 각자의 마스터를 따른다 |
| 발표자 노트 | 발표자 노트 개체 틀은 `idx`와 관계없이 `type`으로 발표자 노트 마스터 개체 틀과 짝이 된다(PowerPoint는 노트 본문을 `idx="1"`, 마스터 본문을 `idx="3"`으로 쓴다). 마스터 텍스트 스타일은 제목, 본문, 기타 모두 `p:notesStyle`이다. 색 대응은 발표자 노트 `p:clrMapOvr` → 발표자 노트 마스터 `p:clrMap`, 배경은 발표자 노트 → 발표자 노트 마스터 순이다 |
| 배경 | 슬라이드 → 슬라이드 레이아웃 → 마스터. `p:bgRef`는 테마의 배경 채우기 목록을 가리킨다 |
| 마스터 도형 표시 | `showMasterSp`: 슬라이드 → 슬라이드 레이아웃 |
| 슬라이드 루트의 배치 props(페이지 그리드) | prop마다 따로: 슬라이드 → 슬라이드 레이아웃 → 마스터 → taffy 기본값. 작성 원문에만 있고 PPTX에는 쓰지 않는다 |
| 표 서식 | 셀 속성 → 표 스타일(`tableStyleId`)의 영역별 서식. 두 영역이 한 셀에 겹치면 모서리 셀 → 첫 행 → 마지막 행 → 첫 열 → 마지막 열 → 세로 띠 → 가로 띠 → 표 전체 순으로 앞이 우선한다. 머리글과 바닥글 행·열은 플래그가 켜져 있고 스타일에 그 영역이 있을 때만 띠에서 빠진다(`testing/powerpoint-probes/table-style-parts`). 덱에 없는 ID는 PowerPoint 기본 제공 표 스타일에서 찾는다. 테두리, 채우기, 3차원(`a:cell3D`)은 셀 자신의 값이 영역의 값보다 우선한다. 영역의 테두리가 `a:lnRef`이면 테마 선 목록의 선에 참조의 색을 `phClr`로 적용하고, 채우기가 `a:fillRef`이면 테마 채우기 목록에서 찾는다. 표 스타일의 `a:tblBg`는 모든 셀 아래에 까는 채우기다 |

- **개체 틀의 짝**: 슬라이드 개체 틀은 `idx`가 같은 슬라이드 레이아웃 개체 틀과 짝이 되고, `idx`가
  없거나 같은 것이 없으면 `type`이 같은 것과 짝이 된다. 슬라이드 레이아웃 개체 틀은 `type`으로
  마스터 개체 틀과 짝이 되며, 마스터에 없는 형식은 대응 표를 따른다(`ctrTitle`은 `title`, `subTitle`
  · `obj` · `chart` · `tbl` · `pic`처럼 내용을 담는 형식은 `body`). 슬라이드 레이아웃에 짝이 없는 슬라이드
  개체 틀은 마스터 개체 틀의 도형 속성(`p:spPr`)을 물려받지 않는다. 마스터의 제목 개체 틀이 타원이어도
  PowerPoint는 그런 슬라이드 제목을 텍스트만으로 그렸다(`testing/powerpoint-probes/ppt-findings`의
  `placeholder-master-ellipse`). 대응 표와 짝이 없을 때의 동작은 PowerPoint 측정으로 고정하고 시험으로
  지킨다.
- **머리글/바닥글**: 날짜, 바닥글, 슬라이드 번호 개체 틀이 슬라이드에 있으면 표시하고 없으면 표시하지
  않는다. 마스터, 발표자 노트 마스터, 유인물 마스터의 `p:hf`는 각 개체 틀의 표시 여부 기본값이다.
- 탐색 순서의 세부, 특히 `fontRef`의 우선순위와 표 스타일 영역의 순서는 PowerPoint가 그린 결과로
  정한 규칙이다. 규칙마다 PowerPoint 기준 렌더와 비교하는 시험을 둔다.

## 텍스트

도형, 표 셀, 차트 텍스트(`c:rich`, `c:txPr`), 발표자 노트의 텍스트는 모두 `TextBody`(본문 속성,
목록 스타일, 문단 목록) 타입으로 표현한다.

- **문단**은 속성, 내용, 끝 글자 속성(`a:endParaRPr`)으로 이루어진다. 내용은 텍스트 구간, 줄바꿈(`a:br`),
  필드(`a:fld`), 수식의 순서 있는 목록이다.
- **글머리 기호(bullet)**: 색, 크기, 글꼴은 각각 「텍스트를 따름」(`a:buClrTx`, `a:buSzTx`,
  `a:buFontTx`)과 명시 값 가운데 하나다. 종류는 없음, 문자, 자동 번호(`ST_TextAutonumberScheme`),
  그림이다.
- **단**: `numCol`, `spcCol`, `rtlCol`.
- **자동 맞춤(autofit)**: 없음(`a:noAutofit`), 텍스트 축소(`a:normAutofit`의 `fontScale`과
  `lnSpcReduction`), 도형 크기 조정(`a:spAutoFit`)이다. PowerPoint는 파일에 저장된 축소 비율과
  도형 크기로 그리고, 텍스트를 고친 뒤에만 다시 계산한다. PowerPoint 16.114에서 열고 저장만 한
  덱은 값이 그대로다(`testing/powerpoint-probes/autofit`).
  - **저장된 값**: 원본에 적힌 자동 맞춤 값(가져온 덱의 `bodyPr`, 작성자가 스키마로 쓴 값)은 그대로
    둔다. 연 덱은 PowerPoint가 열 때처럼 저장된 값으로 그린다.
  - **맞춤 요청**: 도형의 `autofit` prop(`"shrink"`는 텍스트 축소, `"shape"`는 도형 크기 조정)은
    빌드가 텍스트를 맞추라는 요청이다. 레지스트리는 요청한 도형의 자동 맞춤 요소만 쓰고(적힌 값
    없음) 위치를 그 슬라이드의 배치 계획에 기록하며, 빌드는 그 도형을 PowerPoint가 텍스트를 고친 뒤
    계산하는 방법으로 맞춰 결과를 작성 값으로 기록한다. `"shape"`의 상자 높이는 생략할 수 있고, 적으면
    시작 값이며 빌드가 텍스트에서 정한다. 내보낸 PPTX는 맞춘 결과를 담으므로 PowerPoint로 열어도 같은
    그림이고, 다시 가져오면 적힌 값이 되어 그대로 쓴다. 맞추는 범위는 슬라이드 도형 트리의 맨 위 도형이다. 그룹의 구성원은 PowerPoint가
    그룹 크기를 고치는 규칙을 읽지도 측정하지도 못해 맞추지 않고, 마스터와 슬라이드 레이아웃의 개체
    틀은 안내 문구가 넘치도록 만들어져 그곳에 쓴 값을 모든 슬라이드가 상속하므로 맞추지 않는다.
  - **편집**: 편집기가 도형의 텍스트나 상자를 고치는 편집은 같은 실행 취소 단계에서 그 도형에 적힌
    값을 요청으로 바꾼다(`fontScale` · `lnSpcReduction`을 지우고 `autofit="shrink"`, `spAutoFit`은
    `autofit="shape"`). PowerPoint가 다시 계산하는 시점과 같다. 조합 중인 글자를 그리는 겹침도 같은
    함수(`typecore_text::autofit`)로 요청한 도형을 맞추므로 확정 뒤 빌드의 상자와 같다.
  - **배치 잎**: `Box`가 놓는 텍스트 도형은 배치가 상자를 정하므로 늘 맞춘다.
  - **텍스트 축소**: 파일에 적힌 값에서 시작하는 단계 탐색이다. 텍스트가 넘치면 줄 간격 감소
    10 %와 글자 축소 7.5 %를 번갈아 한 단계씩 줄이고(줄 간격 감소는 20 %까지, 글자는 25 %까지),
    들어맞으면 넘치기 직전 단계까지 늘린다. 글자는 축소 비율을 곱해 반올림한 정수 포인트로
    측정한다. 줄 간격 감소는 문단의 백분율 줄 간격에서 뺀다(150 %에서 20 %를 빼면 130 %).
    포인트로 정한 줄 간격은 줄이지 않는다. 저장된 값을 그릴 때도 같은 규칙이다.
  - **도형 크기 조정**: 줄을 가로지르는 방향의 크기가 텍스트와 여백이 필요한 크기 이상이고 그
    1.05배 이하이면 그대로 두고, 아니면 필요한 크기의 (1 + 5/512)배로 바꾼다. 줄을 바꾸지 않는
    텍스트는 줄 방향의 크기도 같은 규칙으로 바꾼다. 회전한 상자는 가운데를 기준으로 커지고, 회전하지
    않은 상자는 고정 위치(위 · 가운데 · 아래)와 첫 문단의 정렬이 가리키는 쪽을 기준으로 커진다.
- **세로 쓰기**: `vert`(`ST_TextVerticalType`)와 `upright`. CJK 문자(`Hang` · `Hans` · `Hant` · `Jpan`)를
  모두 같은 규칙으로 시험한다.
- **필드**: 종류(`type`)와 표시용 캐시 텍스트. 날짜 필드의 캐시 텍스트는 원문이나 덱 속성의 날짜에서
  만들고 시스템 시계를 읽지 않는다.
- **하이퍼링크**: `a:hlinkClick`과 `a:hlinkHover`, 글자의 `a:hlinkMouseOver`의 대상은 타입 링크다. 외부 URL, 슬라이드
  (`NodeId`), 쇼 이동 동작(`ppaction://hlinkshowjump`의 첫·마지막·다음·이전 슬라이드와 쇼 종료),
  사용자 지정 쇼, 파일과 프로그램, 매크로를 구분하고, 클릭 소리(`a:snd`)는 자산이다.
- **수식**: Office 수식(`m:oMathPara`)을 수식 네임스페이스의 타입으로 표현한다.

## 도형과 기하

- **도형 트리**의 항목은 도형(`p:sp`), 그룹(`p:grpSp`), 그림(`p:pic`), 연결선(`p:cxnSp`), 그래픽
  프레임(`p:graphicFrame`: 표, 차트, SmartArt, OLE 개체), 콘텐츠 파트(`p:contentPart`), 대체
  콘텐츠(`mc:AlternateContent`)의 enum이다. 원래 순서가 쌓임 순서다.
- **기하**는 프리셋 도형(preset geometry: `ST_ShapeType` 토큰과 조정값 `a:avLst`)과 사용자 지정
  도형(custom geometry: 가이드 `a:gdLst`, 조정 핸들 `a:ahLst`, 연결 지점 `a:cxnLst`, 텍스트 사각형
  `a:rect`, 경로 `a:pathLst`) 가운데 하나다. 텍스트 변형은 `a:prstTxWarp`(`ST_TextShapeType`)이다.
- **조정값 목록**: PowerPoint는 프리셋 도형의 `a:avLst`가 비어 있거나, 프리셋이 받는 조정값을 표준의
  이름으로 표준이 나열한 순서대로 모두 담을 때만 복구 없이 연다. 일부만 담거나, 하나를 더 담거나,
  프리셋에 없는 이름을 담거나, 같은 이름을 다른 순서로 담으면 복구를 요청하고, 값의 범위는 결과에
  영향을 주지 않는다. 이 동작은 macOS PowerPoint 16.113.4로 측정했고, 측정 도구와 결과는
  `testing/powerpoint-probes/adjust-values`에 있다. 모델 검증은 이 규칙을 어긴 프리셋 도형을 원문
  위치와 함께 거부한다. 덱을 패키지로 조립하는 단계(`typeslides-pptx`의 `assemble`)도 모든 파트가 쓰는
  조정값 목록을 같은 규칙으로 다시 검사하므로, 컴포넌트, 가져온 PPTX, 편집 명령 가운데 어느 경로로 만든
  덱도 이 목록을 쓸 수 없다.
- **기하 계산**은 `typecore-model`의 기하 모듈이 맡는다. 입력은 ECMA-376 1부의 프리셋 도형
  정의(`presetShapeDefinitions.xml`)와 텍스트 변형 정의(`presetTextWarpDefinitions.xml`)다. 텍스트
  사각형은 텍스트 측정이, 연결 지점은 연결선이 쓰므로 렌더러보다 먼저 필요하다.
- **스케치 윤곽선**: 선의 스케치 확장(`ask:lineSketchStyleProps`)은 도형이나 그림의 원래 기하(`a:prstGeom`과
  조정값 또는 `a:custGeom`), 시드, 스케치 종류를 담는다. PowerPoint 16.114는 요소 자신의 기하가 사용자 지정
  도형이면 저장한 기하와 시드, 종류, 요소의 크기, 채우기 유무로 스케치 경로를 만들어 그리고, 저장할 때 그
  경로를 요소 자신의 기하로 쓴다. 기하 모듈의 `sketched_geometry`는 같은 규칙으로 그 경로를 만든다. 저장한
  기하의 경로를 EMU 단위의 정수로 계산하고, 시드로 초기화한 메르센 트위스터(MT19937)의 난수로 선분을 나누고
  제어점을 옮긴다. 여러 조각으로 나누는 호는 조각의 스윕과 시작각을 1/60000도 정수로 반올림한다.
  PowerPoint 16.114가 저장한 스케치 도형과 그림은 시드 없이 작성한 도형 하나를 뺀 모두에서 생성한 경로가
  저장된 경로와 EMU까지 같다(PowerPoint 16.114에서 측정, `testing/powerpoint-probes/sketched-outlines`). 시드가
  없는 스케치는 생성기가 경로를 만들지 않고(`SketchRefusal`), 렌더러는 요소에 쓰인 경로를 그대로 그린다. 시드 없이 작성한 스케치를 PowerPoint는 세션의 시드로 그리고, 저장할 때 쓴 시드는 함께 쓴 경로를 만들지
  않는다. 다시 열면 PowerPoint는 그 시드로 생성기와 같은 경로를 그린다(`sk-seed`). 덱은 외부 입력이라 생성기는
  한 번에 하는 일을 제한한다. 크기는 `a:ext`가 받는 값까지, 저장한 기하는 명령 16,384개까지 받고, 선분 하나는
  4,096조각, 스케치 경로 전체는 명령 262,144개를 넘지 않는다. 호는 한 바퀴까지만 돌고 좌표는 모델이 읽는
  범위로 자른다. 경로의 안내선
  수식은 요소의 크기로 나누는 값이라, 너비나 높이가 0인 요소에는 경로를 쓰지 않고 저장한 기하를 요소 자신의
  기하로 쓴다(`sketched_own_geometry`). 이 규칙은 이 빌드가 정한 것이고 크기가 0인 요소는 PowerPoint로 측정하지
  않았다. 요소 자신의 기하가 프리셋 도형이면 PowerPoint 16.114는 저장한 기하를 그대로 그린다(`sk-draw` 10).
  작성 원문은 스케치 종류와 시드만 정하고, 빌드가 요소의 최종 크기로 경로를 쓴다([components.md](components.md)
  「스케치 스타일」).
- **연결선**의 시작과 끝(`a:stCxn`, `a:endCxn`)은 대상 도형의 `NodeId`와 연결 지점 번호를 담은
  타입 링크다.
- **그룹**에는 자식 좌표계(`a:chOff`, `a:chExt`)가 있다. 그룹에는 개체 틀, 표, 차트를 포함한 모든
  도형 종류가 들어갈 수 있고, 그룹 안의 개체 틀도 「상속」의 탐색 순서를 따른다. PowerPoint 화면은
  개체 틀, 표, 워크시트, GIF 그림이 포함된 선택을 그룹으로 묶지 못하게 하지만, 이런 그룹이 있는
  파일은 복구 없이 열고 다시 저장해도 구조를 유지하며 그룹 안의 개체 틀을 상속한 위치와 서식으로
  그린다. 이 동작은 macOS PowerPoint 16.113.4로 측정했고, 측정 도구와 결과는
  `testing/powerpoint-probes/group-placeholder`에 있다.
- 그룹의 자식 좌표계가 그룹 위치와 다를 때 상속한 위치를 어느 좌표계로 해석하는지는 같은 측정
  도구로 PowerPoint 결과를 재서 정한다.

## 표

- 그래픽 프레임 안의 `a:tbl`은 표 속성(스타일 ID, 머리글 행 · 마지막 행 · 첫 열 · 마지막 열 ·
  줄무늬 행 · 줄무늬 열 플래그), 열 너비 목록, 행(높이와 셀)으로 이루어진다.
- 셀은 `gridSpan`, `rowSpan`, `hMerge`, `vMerge`, 셀 속성(여백, 세로 맞춤, 텍스트 방향, 테두리,
  채우기, 3차원), 텍스트 본문으로 이루어진다. 병합으로 가려진 셀도 모델 요소다. PowerPoint 파일의 가려진
  셀에 텍스트가 남아 있을 수 있고, 왕복에서 그 텍스트를 보존해야 하기 때문이다.
- 모델 검증은 병합 플래그와 span이 서로 맞는지 검사한다.
- 표 스타일 파트는 GUID로 식별하는 스타일 정의를 담는다. PowerPoint 기본 제공 표 스타일의 정의는
  측정과 렌더에 필요하므로 `typeslides-model`에 정의 표로 둔다.

## 차트

- 차트 파트(`c:chartSpace`)는 차트 스키마를 같은 대응 규칙으로 표현한다.
- 계열의 이름, 항목, 값에는 통합 문서(workbook) 셀 범위(`c:f`)와 캐시(`c:strCache`,
  `c:numCache`)가 있다. PowerPoint는 캐시로 그리고, 데이터 편집은 통합 문서로 한다.
- **작성한 차트**: 데이터는 컴포넌트 props의 리터럴이다. 모델은 이 데이터로 캐시와 셀 범위를 채우고,
  `typeslides-pptx`는 같은 데이터로 내장 통합 문서(SpreadsheetML의 최소 파트 구성)를 만들어
  `c:externalData`로 연결한다. PowerPoint에서 「데이터 편집」을 누르면 이 통합 문서가 열린다.
- **가져온 차트**: 통합 문서 바이트를 그대로 보존한다. 데이터를 바꾸면 통합 문서를 새로 만들고,
  원래 통합 문서의 다른 시트와 서식을 잃는다는 사실을 편집하기 전에 화면에 표시한다. 쓰기 단계는
  차트의 셀 범위(`c:f`)가 보존한 통합 문서에 있는 시트를 가리키는지, 그 시트의 셀 범위(`dimension`,
  없으면 셀이 있는 범위) 안에 있는지 검사하고, 벗어난 범위를 쓴 패키지의 발견 사항으로 기록한다.
  `typeslides export`는 이를 경고로 출력한다. 정의된 이름과 다른 통합 문서를 가리키는 수식(`[1]Sheet1!A1`)은
  검사하지 않는다.
- 차트 스타일과 색 파트(`cs:chartStyle`, `cs:colorStyle`)와 확장 차트(`cx`)도 같은 대응 규칙으로
  모델링한다. 차트 안 도형(`c:userShapes`)은 차트 그림(`cdr`) 파트다.
- 차트 스타일 파트, 차트 색 파트, 차트 안 도형 파트, 테마 재정의 파트는 `Deck::charts`의 각 차트에
  둔다(`style`, `colors`, `user_shapes`, `theme_override`). 쓰기 단계는 차트 안 도형 파트를 차트 파트와
  관계로 연결하고 그 관계를 `c:userShapes`에 적으므로, 읽은 차트 파트에는 `c:userShapes`를 남기지
  않는다. 테마 재정의는 다른 덱에서 붙여 넣은 차트에 PowerPoint가 남기는 파트이고, 쓰기 단계는
  슬라이드 레이아웃과 슬라이드의 테마 재정의 다음 번호(`ppt/theme/themeOverrideN.xml`)로 쓴다.
- 셀 범위를 참조하지 않는 리터럴 데이터 차트에서 걸러 낸 항목의 캐시(`c16:filteredLitCache`)는 한 요소
  이름에 타입이 셋이다. 숫자 값은 `c16:numCache`, 문자열은 `c16:strCache`, 다단계 항목 이름은
  `c16:multiLvlStrCache`를 담는다. MS-ODRAWXML은 이 요소를 둘 상위 요소를 정하지 않으므로 범용 확장
  목록이 세 타입을 모두 담고, 담은 캐시 요소를 선언한 타입으로 읽는다.
- **읽기 층**: `typecore_model::chart::read`는 슬라이드 범위와 차트 파트로 그리기에 쓰는 값
  (`ChartData`)을 만든다. 캐시의 점은 `@idx` 순서로 읽고, 유한한 수로 읽히지 않는 값은 0으로 둔다.
  계열의 자동 색과 테마 글꼴은 범위의 팔레트와 테마로 정한다. 채우기, 선, 효과와 `c:style`의 모양은
  `typeslides-render`가 차트 파트의 관계로 읽는다.
- **확장 차트**(extended chart: 상자 수염, 깔때기형, 히스토그램, 파레토, 선버스트, 트리맵, 폭포)는
  덱의 파트다(`Deck::extended_charts`). 확장 차트 하나는 차트 파트(`cx:chartSpace`)와, 그 옆의 차트
  스타일 파트와 차트 색 파트로 이루어진다. 그래픽 프레임은 `cx:chart`의 관계로 차트 파트를 가리킨다.
  읽기는 차트, 차트 스타일, 차트 색 파트를 모두 타입으로 읽고, 쓰기는 `ppt/charts/chartExN.xml`,
  `styleN.xml`, `colorsN.xml`로 쓴다. 확장 차트의 통합 문서는 `cx:externalData`가 가리키는 덱
  파일이며, 작성한 데이터로 통합 문서를 만들지 않는다.
- PowerPoint는 확장 차트의 그래픽 프레임을 확장 차트 버전 네임스페이스(`cx1`, 깔때기형은 `cx2`)를
  요구하는 `mc:Choice`에 쓴다. 모델은 이 두 네임스페이스를 이해하는 네임스페이스로 다루어 그 분기를
  고르고 프레임을 도형 트리에 두며, 쓰기는 고른 분기에 그 네임스페이스 선언을 다시 쓴다. 다른
  버전을 요구하는 분기(지역 지도)는 고르지 않고 `mc:Fallback`을 읽는다.
- **확장 차트 읽기 층**: `typecore_model::chartex::read`는 슬라이드 범위와 확장 차트 파트로
  그리기에 쓰는 값(`ChartExData`)을 만든다. 계열은 `cx:dataId`가 가리키는 `cx:data` 캐시에서 범주
  수준과 값을 점 번호 순서로 읽고, 계열 하나당 점은 100000개, 범주 수준은 16개까지 읽는다. 차트
  종류는 첫 계열의 `@layoutId`로 정한다. `clusteredColumn`은 히스토그램이고, 옆에 `paretoLine` 계열이
  있으면 파레토다. 테마의 강조 색, `tx1`, `bg1`, 보조 글꼴은 범위의 팔레트와 테마로 정하고, 채우기와
  선과 텍스트 본문은 파트의 스키마 값을 그대로 빌린다.
- 히스토그램의 구간(`bins`)과 사분위수(`quartile`)도 읽기 층이 계산한다. 구간은 정렬한 값의 이진
  탐색으로 세고 1000개까지 만든다. PowerPoint가 `val` 특성으로 쓴 구간 규칙(`<cx:binCount val="5"/>`)도
  스키마의 텍스트 형식과 같이 읽는다. 차트 스타일과 색 파트(`cs:`)는 편집할 때 쓰도록 보존하고 그리기에는
  읽지 않는다.

## SmartArt

- SmartArt 하나는 데이터 모델(`dgm:dataModel`의 점과 연결), 레이아웃 정의(`dgm:layoutDef`), 빠른
  스타일(`dgm:styleDef`), 색(`dgm:colorsDef`), 그림 캐시(`dsp:drawing`) 파트로 이루어진다.
- 데이터 점(`dgm:pt`)이 모델 요소이고, 점의 텍스트는 공통 텍스트 타입이다.
- SmartArt의 그림 캐시는 `typecore-layout`의 SmartArt 배치 엔진이 만든다. 엔진은 파일에 든 레이아웃
  정의를 데이터 모델 위에서 해석한다(ECMA-376 Part 1 §21.4). `forEach`, `choose`, `presOf`로 레이아웃
  트리를 만들고, 제약과 규칙을 풀고, 알고리즘 `composite`, `lin`, `snake`, `cycle`, `hierRoot`,
  `hierChild`, `pyra`, `tx`, `sp`, `conn`으로 도형을 놓는다. 규칙은 PowerPoint 16.114가
  저장한 그림 캐시로 확인한다(`testing/powerpoint-probes/smartart-algorithms`).
- 도형의 채우기와 선은 스타일 레이블에 따라 빠른 스타일과 색 정의에서 정한다. 색 목록의 `repeat`은
  목록의 색을 처음부터 되풀이한다. `span`은 첫 색에서 마지막 색까지, `cycle`은 마지막 색까지 나아갔다가
  첫 색으로 되돌아오는 순서로 도형마다 색을 정하고, 이웃한 두 색 사이는 앞 색에 색조, 채도, 밝기
  오프셋을 더해 나타낸다. 색조 오프셋은 `hueDir`과 관계없이 늘 음수 방향이다.
- 데이터 모델의 연결은 문서 점에서 시작하는 트리로 읽는다. 두 번째 부모를 주거나 순환을 만드는 연결은
  버린다. 축 목록은 16단계까지, 한 번 탐색한 결과는 점 1만 개까지이고, 레이아웃 노드 5만 개나 정의
  항목 방문 50만 번을 넘는 정의는 배치하지 않는다. 이런 SmartArt는 읽은 그림 캐시를 쓰고, 캐시가 없으면 그리지 않은
  요소로 보고한다.
- 규칙이 글꼴 크기를 한 단계씩 낮추는 동안 단계마다 하위 트리를 다시 배치하므로, 다이어그램 하나에
  작업량 예산(건드린 노드 200만 개)을 둔다. 예산을 다 쓰면 그 다이어그램의 규칙은 더 내려가지 않고
  크기를 그 시점의 값으로 두며, 배치 결과를 `LayoutInfo::diagram_notes`에 `RuleWorkSpent`로 알린다.
  한 단계가 넘침을 바꾸지 못하면 그 규칙도 거기서 멈춘다.
- 텍스트 노드가 자기 규칙(`rule`)을 문서 순서로 가지면, 텍스트가 상자에 들어가지 않는 동안 글꼴 규칙은
  글꼴을 규칙 값까지 1pt씩 낮추고, `h` 규칙은 지금 높이와 제약 높이에 `fact`를 곱한 값 사이를 공유
  탐색으로 찾아 가장 적게 키운 높이를 쓴다. `h`가 `INF`이면 텍스트가 필요한 만큼 키운다
  (`process1`: 글꼴 18pt, 높이 1.5배 규칙 안의 높이).
- 도형 상자의 좌표는 0 쪽으로 버려 정수 EMU로 쓴다(음수 좌표도 같다).
- 고리(`cycle`)의 노드 사이에서 `connRout`이 `curve`나 `longCurve`인 2차원 연결선은 고리 원 위의 호다. 원이
  앞 노드의 윤곽을 벗어나는 각에서 다음 노드의 윤곽에 들어서는 각까지 이으며, 머리가 없으면 `blockArc`,
  양쪽에 있으면 양 끝에서 머리 길이만큼 들어온 `leftRightCircularArrow`로 그린다. 머리가 하나이면 경로가
  `longCurve`인 것과 머리가 시작에 있는 것 가운데 하나만 참일 때 `leftCircularArrow`, 아니면 `circularArrow`이고,
  머리가 시작에 있으면 화살의 두 각이 0.06라디안 돌아간다(`leftCircularArrow`는 뒤로, `circularArrow`는 앞으로).
  PowerPoint 16.114에서 측정: 노드 셋과 다섯의 고리에서 머리와 경로를 모두 바꿔 그린 연결선의 모양과 각이 이
  규칙과 같다(`smartart-algorithms`의 `readings-consts` `ring-*`). 두께는 연결선 높이의 0.6배, 머리는
  그 높이만큼 넓고 절반만큼 길며, 상자는 원의 상자에 두께의 절반과 머리 너비를 더한 정사각형이다.
- 같은 글꼴 크기를 나눠 쓰는 텍스트 노드 묶음은 모두가 들어가는 가장 큰 정수 크기로 쓴다(`hierarchy4`:
  첫 줄 상자 네 개가 같은 46pt). PowerPoint는 시작 크기에서 규칙 값까지 구간을 1pt 이하가 될 때까지
  반씩 줄이며, 가운데 크기를 정수로 반올림해 잰다. 탐색이 끝난 반올림 전 크기는 시작 크기와 규칙 값
  사이 구간을 2의 거듭제곱으로 나눈 눈금 위에 있다. 글이 들어가는 크기가 위쪽으로 끊김 없이 이어지면
  그 눈금은 쓴 정수 크기 이하로 반올림되는 눈금 중 가장 큰 것이다(5pt부터 65pt까지는 64등분). 다른 여백을 참조하는 여백(`rMarg`가
  `lMarg`를 참조)은 이 반올림 전 크기로 구하고, 글꼴 크기를 직접 참조하는 여백은 쓴 정수 크기를 따른다
  (`hlist6`: `lMarg`는 27pt의 절반, `rMarg`는 26.5625pt의 절반,
  `testing/powerpoint-probes/smartart-algorithms/readings-fitm`).
- 왼쪽과 오른쪽 가장자리(`l`과 `r`)를 함께 받은 노드의 너비는 `r`에 `rOff`를, `l`에 `lOff`를 더한 두
  가장자리 사이이고, 위쪽과 아래쪽도 같다(`vprocess5`: 글 노드의 `rOff`가 화살표 너비의 -0.7배).
  다른 노드의 모양에 합쳐 그리는 글 노드(`hideGeom`)는 그 글 노드 자신의 상자에 자기 모양의 글 사각형을
  적용해 글을 놓고 맞춘다(`vprocess5`: `roundRect`의 글 안쪽 여백). `pyra` 아래의 글 노드는 모양과
  관계없이 상자 전체에 놓는다(`pyra-acct`).
- 한 노드의 너비를 같은 노드의 높이에 대한 하한으로 주는 제약(`op="gte"`, `type="w"`, `refType="h"`)은
  자리가 모자라 너비를 늘릴 수 없으면 높이를 낮춰 지킨다(`circularpicturecallout`: 너비가 높이의 2배
  이상이어야 하는 자식이 프레임보다 넓어질 수 없으면 높이가 너비의 절반이 되고 프레임 가운데에 놓인다).
- 텍스트 노드가 자기 `w`나 `h`에 둔 규칙은 다른 노드를 참조하는 제약(`w` = 0.1 × `userW`)이면 참조한 값의
  `fact`배를 목표로 하고(`fact` 1이면 `userW` 자체), 값으로 준 제약이면 지금 값의 `fact`배를 목표로 한다.
  규칙은 문서 순서로 적용한다. 길이 규칙은 지금 값과 목표 사이를 공유 탐색(5회, 1/32 단위)으로 찾아 글이 들어가는
  가장 작은 변화에서 멈추고, 목표까지 가도 들어가지 않으면 목표에 머문 채 다음 규칙으로 간다. 글꼴 규칙이
  글꼴 크기를 정한 뒤에는 목표에 머문 길이를 그 크기에서 다시 탐색해 들어가는 가장 작은 변화로 되돌린다
  (`circularpicturecallout`: 너비 0.1 × `userW`와 규칙 `w` `fact` 1, `primFontSz`는
  `testing/powerpoint-probes/smartart-algorithms/readings-ruw`). 연결선의 글은 길이가 두 끝을 놓은 뒤에야
  정해지므로 이 규칙이 길이를 옮기지 않는다(`bprocess3`, `hierarchy2`).
- `lin`, `snake`, 계층 알고리즘의 `horzAlign`과 `vertAlign`은 자식 묶음을 노드 상자 안에 맞추는 위치를 정한다
  (기본은 가운데). 컴포지트가 너비도 높이도 주지 않은 노드는 담은 것의 상자를 가지므로 맞출 자리가 없다
  (`hierarchy6`).
- 레이아웃 노드의 `zOrderOff`는 아무것도 그리지 않는 노드까지 센 트리의 문서 순서에서 그 노드를 그만큼
  옮긴다. 옮김은 문서 순서로 하나씩 적용한다(`bullettimeline`: 구분선 컴포지트 안의 두 도형이 각각 한 칸
  앞으로 가도 컴포지트 노드가 앞에 있어 쓴 순서가 그대로다. `snapshotpicturelist`).
- 2차원 연결선이 `srcNode`와 `dstNode`로 노드를 이름으로 부르면, 흐름 안에 있어도 슬롯에 머물지 않고
  그 두 노드 사이를 잇는다. 이름이 같은 표시가 노드마다 있으면 연결선 앞쪽의 마지막 표시와 뒤쪽의 첫
  표시를 잇는다(`numbereddotshorizontal`: 번호 원 사이의 선). 머리가 양쪽 모두 없으면 간격만큼 긴 `rect`
  막대이고, 두께는 `stemThick`이다. 다른 텍스트 노드가 같은 점을 보여 주면 연결선의 글 사각형은 그 노드의
  글 사각형이며, 글은 36pt 가운데 맞춤의 빈 문단 하나와 22860 EMU 안쪽 여백이다.
- 흐름(`lin`, `snake`)의 자식 묶음을 가운데에 놓거나 상자에 들어가는지 볼 때는 공백(`sp`)이 차지하는 자리도
  센다. 공백 앞의 도형 하나는 공백과 함께 한 덩어리로 가운데에 놓이고, 공백과 도형이 상자보다 크면 둘을
  함께 줄인다(`pyramid2`, `testing/powerpoint-probes/smartart-algorithms/readings-rdes`). 그려지는 도형을
  가진 `sp`는 공백만 담은 노드로 보지 않는다.
- 루트의 목록이 후손에 쓴 너비와 간격은 루트의 탐색 배율을 따른다. 노드의 크기는 제약이 정한 상자와
  자식이 차지한 범위의 합집합이다(`lin`이 줄이지 않는 축, 또는 자기 규칙이 그 축 크기를 `INF`로 둔 노드).
  다른 노드의 너비를 하한으로 읽는 제약(`gte`)은 그 노드의 내용 너비를 읽는다. `userH`처럼 다른 노드의
  높이를 참조로 내려 보낸 값은 읽을 때마다 다시 구해, 그 사이 배율이 바뀐 높이를 따른다.
- 배치 엔진은 그래픽 프레임의 배치 결과 크기에 도형을 놓고, 노드 텍스트는 덱의 글꼴로
  `typeslides-text`에서 측정한다. 뷰어는 이 그림 캐시를 그리고, PowerPoint는 정의에서 그림을 다시
  만든다.
- 노드 텍스트의 줄은 텍스트 상자처럼 크기의 1.2배가 아니라 그 줄 글자를 그리는 서체 자체의 줄
  높이(`FaceExtents::face_line`)로 놓는다. 한 줄은 그 줄 글자를 그리는 서체들과 런의 라틴 서체의 줄을
  합친 높이를 쓴다. 기준선 위쪽은 그중 가장 높은 줄의 위쪽 높이, 아래쪽은 가장 깊은 줄의 아래쪽
  깊이이고, 문단의 다른 줄이 어느 서체인지는 보지 않는다. 문단 앞 간격 비율은 첫 줄의 높이로, 뒤 간격
  비율은 마지막 줄의 높이로 계산한다. 배치 엔진이 글꼴 크기를 고를 때도 같은 줄로 높이를 재고,
  가운데 맞춤 블록처럼 마지막 줄의 하강선까지를 블록 높이로 본다.
  높이의 한도는 노드의 텍스트 사각형과, 행을 프레임에 맞춰 줄이기 전 제약 크기(프레임 너비, 그
  0.6배 높이)인 노드의 텍스트 사각형 중 낮은 쪽이다. 공백 없이 이어 쓴 라틴 글자와 동아시아 글자는
  그 경계에서 나눠 단어 너비를 잰다(`testing/powerpoint-probes/smartart-lines`).
- 가져온 SmartArt는 읽은 그림 캐시가 데이터 모델의 텍스트를 보여 주는 동안 그 캐시를 쓴다. 캐시가
  없거나, 캐시에 없는 문단을 데이터 모델이 담거나, 데이터 모델에 없는 문단을 캐시가 보여 주면 배치
  엔진이 그림 캐시를 다시 만든다. 편집 중 다시 빌드할 때는 데이터, 레이아웃 정의, 빠른 스타일, 색,
  읽은 캐시, 프레임 크기가 그대로인 SmartArt의 그림 캐시를 다시 쓰고, 바뀐 SmartArt만 다시 배치한다.
- 렌더러는 그림 캐시를 그린다(「렌더」, `architecture.md`). 그래픽 프레임은 `dgm:relIds`의 `r:dm`
  관계로 다이어그램을 가리키고, 그림 캐시가 없는 다이어그램은 그리지 않은 요소로 보고한다. 모델은
  그림 캐시 파트의 관계를 두지 않으므로 그림 캐시 도형의 그림 채우기는 찾지 못한다.
- 패키지에서는 SmartArt를 보여 주는 슬라이드가 그림 캐시 파트를 관계(`diagramDrawing`)로 연결하고,
  데이터 모델의 `dsp:dataModelExt`가 그 관계 ID를 가리킨다. 모델은 그림 캐시를 다이어그램에 두고 이
  확장은 두지 않는다. 확장은 패키지 작성기가 쓴다.
- 기준은 PowerPoint의 그림 캐시다. 작성한 덱을 PowerPoint for macOS에서 열어 저장하고, 저장된 그림
  캐시와 엔진의 결과를 도형마다 비교한다(`testing/powerpoint-probes/smartart-drawing`).

## 그림과 미디어

- **그림 채우기**(`a:blipFill`): 그림 자산, 자르기(`a:srcRect`), 늘이기와 바둑판식 채우기, 그림
  효과(`a:blip` 아래의 색 변환 효과), 회전 맞춤.
- **SVG 그림**은 `asvg:svgBlip` 확장과 PNG 대체 그림의 쌍이다.
- **그림 수정**(picture corrections): blip의 확장 `{BEBA8EAE-BF5A-486C-A8C5-ECC9F3942E4B}`의
  `a14:imgProps/a14:imgLayer`는 원본 그림을 그림 계층으로 담고, `a14:imgEffect` 하나에 수정 하나를 담는다.
  blip 자신은 수정한 그림이다. PowerPoint 16.114는 blip을 그대로 그리고, 덱을 열거나 저장할 때 다시 계산하지
  않으며, 서식 창에서 수정 값을 바꿀 때만 그림 계층에서 다시 계산한다. 그림 계층은 PNG나 JPEG 파일이어도
  되지만 관계는 언제나 hdphoto 관계(`http://schemas.microsoft.com/office/2007/relationships/hdphoto`,
  `RelKind::HdPhoto`)다. 그림 계층을 이미지 관계로 연결하면 PowerPoint가 덱을 복구하고, 그림 계층과 blip이 한
  파트이면 적힌 수정 값을 버린다. 요소는 설정한 순서와 관계없이 `a14:sharpenSoften`,
  `a14:colorTemperature`(`colorTemp`, 켈빈), `a14:saturation`(`sat`), `a14:brightnessContrast`(`bright` 다음
  `contrast`) 순서로 쓰고, 원래 값인 수정은 쓰지 않는다. 수정한 그림은 원본과 같은 픽셀 크기의 RGBA PNG다
  (PowerPoint 16.114(macOS)에서 측정, TypeCORE의 `testing/powerpoint-probes/picture-corrections`).
  `typecore_image::corrections`가 이 그림을 계산한다. 수정은 선명도, 온도, 채도, 밝기, 대비 순서로 적용하고,
  파일이 적는 순서도 같다. 선명도 밖의 수정은 직선 색(알파를 곱하지 않은 색)에 적용한다.
  - 선명도 `a`(-1에서 1): 선형 광에 알파를 곱한 값의 색 채널과 알파에 똑같이 적용하고, 결과를 다시 알파로 나눠
    [0, 1]로 자른다. 그림 밖의 픽셀은 가장 가까운 가장자리 픽셀의 값으로 본다. 표준 편차 `σ`의 가우시안 `G`는
    픽셀마다 그 픽셀 넓이에서 적분한 가우시안을 가중치로 삼고, 양쪽으로 `ceil(3σ)` 픽셀(적어도 1)까지 두고 합이
    1이 되게 나눈 뒤 행 방향과 열 방향으로 차례로 적용한다. 선명하게(`a > 0`)는 `in + a(in − G(in))`이고
    `σ = 4a` 픽셀로 그림의 크기와 관계없다. 부드럽게(`a < 0`)는 `G(in)`이고 `σ`는 그림의 긴 변 픽셀 수에
    `0.005|a|`를 곱한 값이다. 작은 `σ`에서는 픽셀 가운데의 값이 아닌 적분이 PowerPoint의 퍼짐과 맞는다(256픽셀
    그림의 -25%, `σ` 0.32: 회색 128 위의 흰 점이 236이 되고, 가운데 값으로는 252가 된다).
  - 온도 `T`(켈빈): 선형 광(sRGB 전달 함수를 푼 값)에서 채널마다 바꾼다. 6500 K 아래에서는
    `a = (T − 1500) / 5000`, `s = 1 − a`로 빨강에 `1 − 0.2s`를 곱하고 초록을 `1 − 0.25s²`로, 파랑을 `a`로
    나누며, 나눈 값이 1에 이르면 1로 둔다(1500 K에서 파랑 0은 0으로 남는다). 6500 K 위에서는
    `w = (T − 6500) / 5000`의 비율로 빨강 1.25배(0.8 이상은 1), 초록 그대로, 파랑 0.7배인 색 쪽으로 섞는다.
    알파를 곱한 색에서 시작해 결과를 다시 직선 색으로 쓰므로, 투명한 픽셀은 더 어두워진다.
  - 채도 `s`(1이 원래 값): 빨강 · 초록 · 파랑의 단순 평균 `L`에 대해 채널마다 `L + s'(c − L)`로 바꾸고
    [0, 1]로 자른다. 1 이하에서는 `s' = s`이고, 1을 넘으면 `s' = 1 + (s − 1)m/4`다. `m`은 채널이 [0, 1]을
    벗어나기 전까지 색을 `L`에서 더 밀어낼 수 있는 정도이고, 1/256 안의 회색이면 0이다.
  - 밝기 `b`: 선형 광을 1/2.2제곱한 값에 음수에서는 `1 + b`, 양수에서는 `1/(1 − b)`를 곱한다. 1이면 모든
    채널이 흰색이다.
  - 대비 `c`: (0, 0), (1/4 + d, 1/4), (3/4 − d, 3/4), (1, 1)을 지나는 자연 3차 스플라인
    (`d = min(|c|/4, 0.2499999)`)을 256단계 표로 만들어 8비트로 자르고, 음수 대비는 그 표의 역을 쓴다. 선형
    광을 1/2.2제곱한 값을 가장 가까운 단계에서 찾아 바꾸고, 알파도 같은 표로 바꾼다. 그래서 강한 음수 대비는
    그림 전체를 반투명하게 만든다.

  PowerPoint 16.114(macOS)에서 측정한 그림과 비교하면, 불투명한 그림은 밝기 · 채도 · 온도에서 1단계 안이고,
  선명도는 흰 점 · 검은 점 · 계단이 있는 회색 영역에서 부드럽게가 2단계, 선명하게가 50%까지 1단계, 75%와
  100%에서 4단계까지 다르다. 색 띠와 가장자리 근처에서는 부드럽게가 3단계(4배 큰 그림의 -50%는 4단계)까지,
  선명하게가 75%와 100%에서 0 근처로 내려가는 채널에서 6단계까지 다르다.
  대비는 곡선이 가장 가파른 곳(+80%에서 5단계까지)을 빼면 2단계 안이다. 표의 1단계가 그곳에서 출력의 여러
  단계에 걸치기 때문이다. JPEG 원본은 디코더의 픽셀 차이로 3단계까지 더 다르고, 일부만 투명한 픽셀에는 한계를
  두지 않는다. 마지막 1단계는 플랫폼의 이미지 연산에 따라 달라지므로 한계를 0이 아니라 1단계로 둔다.
  디스플레이 감마는 흔한 디스플레이의 값인 2.2로 고정하고, 완전히 투명한 픽셀은 검정으로 쓴다. 연산은 `libm`의
  `f64`라 모든 대상에서 같은 바이트를 내고, 작업량은 그림의 픽셀 수에 비례하며 선명도에서는 가우시안의 폭에도
  비례한다. 선명도는 그림 전체가 아니라 가우시안이 걸치는 `2 ceil(3σ) + 1`행만 담는다(예산의 4096픽셀 폭과
  부드럽게 -100%에서 16 MiB). 그림은 `typecore-image`의 픽셀 예산 안으로 디코딩하므로, 더 큰 그림은 줄인
  크기로 수정한다.
  작성 원문이 수정한 그림(`picture`)을 적지 않으면 빌드가 계산해 자산 저장소에 넣는다(components.md 「그림
  수정」). 빌드는 계산한 그림을 원본의 `AssetId`와 수정 값으로 기억하므로(`typeslides_registry::Bakes`) 수정
  값이 그대로인 편집은 다시 계산하지 않고, 한 그림의 수정 값을 바꾼 편집은 그 그림만 한 번 계산한다. 기억하는
  것은 마지막 전체 빌드가 가리킨 그림마다 식별자 · 길이 · 약한 참조 하나와, 가장 최근에 쓴 그림들의 바이트다.
  바이트는 마지막에 쓴 그림 하나에 더해 64 MiB(`BAKE_BUDGET`)까지만 두고, 오래 쓰지 않은 그림부터 놓는다. 그림의
  바이트는 다른 자산처럼 저장소의 상한 아래에서 해제되고, 해제한 그림을 다시 읽을 때는 빌드가 둔 바이트를 쓰며,
  그것도 놓았으면 원본에서 다시 계산한다(`Assets::insert_computed`).
  선명도는 읽는 그림과 쓰는 픽셀 밖에 픽셀 예산 크기의 그림 한 장(48 MiB, `WORK_BUDGET`)까지만 담고, 담을 양을
  할당하기 전에 계산해 넘으면 거부한다. 선명하게의 `σ`는 4픽셀 이하라 가우시안이 25탭 안이고, 부드럽게는
  `σ` 8까지 49탭 안에서 바로 적용하며, 그보다 크면 그림을 흐림이 닿는 만큼 가장자리 픽셀로 넓혀
  `ceil(σ / 2.5)`배 줄인 그림에서 흐리게 한 뒤 다시 키운다. 이렇게 흐린 그림은 바로 흐린 그림과 4단계 안이다.
  그래서 작업량은 그림의 변 길이가 아니라 픽셀 수를 따른다.
  편집 중의 미리 보기(`Preview`)는 그림 계층을 그려지는 크기로 줄여 같은 규칙을 적용하고,
  선명하게의 반지름도 같은 비율로 줄이므로 비용은 그려지는 크기를 따른다. 값을 끌어 바꾸는 동안의 단계
  (`Preview::step_for`)는 켜진 수정에 따른 픽셀당 비용(`STEP_COST`, 데스크톱과 WebAssembly가 따로 잰 값)으로
  30 ms 안에 드는 절반 크기 가운데 그려지는 크기를 덮는 가장 작은 크기에서 계산하고, 끌기를 멈추면 미리
  보기 전체로 한 번 계산한다(`Preview::correct`). 4000×3000 그림을 4×3 cm로 그릴 때 밝기 단계는 12 ms,
  16×12 cm로 그릴 때 밝기와 온도 단계는 20 ms 안이다(측정값). 전체 그림은 소유자가 빌드 밖에서
  계산한다. `Bakes::set_deferred`를 켠 빌드는 계산할 그림 자리에 임시 그림(원본을 1920×1080 이상인 가장
  작은 크기까지 반씩 줄여 그 값으로 수정한 그림, `provisional_preview`와 `provisional_picture`)을 넣고
  `PendingBake`로 남긴다. 미리 보기로 같은 그림을 만든 소유자가 `Bakes::offer_provisional`로 넘기면 다음 빌드는
  원본을 다시 디코딩하지 않고 그 그림을 쓴다. 원본을 읽지 못한 계산은 실패로 기록되어 다음 빌드가 진단으로
  알리고, 파일이 바뀐 빌드(`Bakes::forget_unreadable`)부터 다시 읽는다. 소유자는 이를 다른 스레드에서
  실행(`PendingBake::run`)한 뒤 다시 빌드하고, 그 빌드는 계산 없이 완성된 그림을 넣는다. 패키지로 쓰는 덱에는
  임시 그림이 들어가지 않는다. 쓰기 전에 `complete_bakes`가 임시 그림을 계산한 그림으로 바꾸기 때문이다.
- **오디오와 비디오**: 내장 또는 링크, 포스터 프레임 그림, 재생 구간과 페이드와 책갈피(`p14:media`).
- **자막 트랙**(caption track): `p14:media`의 확장 `p173:tracksInfo`가 트랙 목록을 담고, 트랙
  (`p173:track`)의 `r:embed`와 `r:link`는 트랙 관계(`RelKind::Track`)로 WebVTT 덱 파일이나 주소를
  가리킨다. 관계 형식과 내용 형식은 MS-PPTX 2.1.3대로
  `http://schemas.microsoft.com/office/2017/04/relationships/track`와 `text/vtt`이고, 파일은
  `ppt/media/`에 쓴다.
- **OLE 개체**(`p:oleObj`): 내장 패키지 자산, 미리 보기 그림, 프로그램 ID.
- **잉크**(ink): 콘텐츠 파트(`p:contentPart`, `p14:contentPart`, `a14:contentPart`,
  `cdr14:contentPart`)의 `r:id`는 InkML 파일을 가리키는 잉크 관계(`RelKind::Ink`)다. InkML은 스키마가
  없으므로 덱 파일의 바이트로 둔다. 획을 새로 쓸 때(`typecore_model::ink::write_inkml`)는 PowerPoint
  16.114가 쇼의 잉크를 유지할 때의 형태로 쓴다(viewer.md 「잉크 저장」,
  `testing/powerpoint-probes/ink-keep`). 쓰기는 MS-ODRAWXML 2.1.4대로 `ppt/ink/`에 내용 형식
  `application/inkml+xml`로 쓰고 사용자 지정 XML 관계 형식으로 연결한다. `inkXml` 관계
  형식(`http://schemas.microsoft.com/office/2011/relationships/inkXml`)으로 연결한 콘텐츠 파트는 잉크
  관계와 구별해 `RelKind::InkXml`로 읽고 같은 관계 형식으로 다시 쓴다. 이 관계 형식은 공개 스키마와
  MS-ODRAWXML에 없고, PowerPoint는 이렇게 연결한 콘텐츠 파트를 그리지 않으므로 렌더도 그리지 않는다.
  같은 콘텐츠 파트를 사용자 지정 XML 관계로 연결하면 PowerPoint가 획을 그린다(macOS PowerPoint
  16.113.4, `testing/powerpoint-probes/ink-relationship`).
  PowerPoint 16.114는 InkML 채널의 길이 단위로 `cm`과 `in`만 읽는다. `m`, `mm`, `pt`, `pc`, `himetric`
  가운데 하나를 쓴 잉크가 있으면 덱을 복구할지 묻고, 복구하면 그 잉크 파트와 콘텐츠 파트 요소를 지운다
  (`dev`처럼 길이가 아닌 단위는 읽는다). 그래서 이런 잉크는 그리지 않고(`read_inkml`이 획을 내지 않는다),
  읽을 때 그 파트에 진단을 남긴다. 파트의 바이트는 그대로 둔다.
- **자산 저장소**(`typecore_model::assets`): 자산은 내용의 BLAKE3 해시(`AssetId`)로 식별하고 같은 바이트는
  여러 경로가 가리켜도 한 벌만 둔다. 작성한 덱의 미디어 파트 이름(`ppt/media/image1.png`부터)은 첫
  사용 순서로 매긴다. 덱의 소유자가 자산을 다시 읽을 출처(덱 폴더, 패키지 파일)를 저장소에 연결하면,
  저장소는 보유량이 상한을 넘을 때 가장 오래전에 읽은 자산부터 해제하고, 해제한 자산은 다시 읽을 때
  해시를 확인한다. 해시가 다른 파일은 쓰지 않는다. 출처가 없으면 아무것도 해제하지 않고, 덱이 가리키는
  파일의 바이트를 덱을 닫을 때까지 보유한다. 한 덱의 사본(소유자가 보유한 덱 파일, 증분 빌드(`Memo`)가
  다음 빌드에 쓰려고 보관하는 빌드, 소유자가 보여 주는 빌드)은 저장소 하나를 공유한다. 바이트는 한 벌만
  두고, 한 사본에서 해제한 바이트는 모든 사본에서 해제되며, 어느 자산을 먼저 해제할지는 모든 사본이
  공유하는 읽은 순서로 정한다. 빌드는 덱 파일이 가리키는 내용을 읽지 않고 그대로 가리키며, 어느 사본도 가리키지 않는 내용은
  마지막 사본과 함께 버린다. 상한은 데스크톱 메모리 목표(유휴 600 MB 이하)의 4분의
  1인 150 MB(`ASSET_BUDGET`)이고, 슬라이드 여섯 개를 차례로 40번 열어도 보유량이 상한 안에서 일정한지
  시험한다.
- **패키지에서 연 덱의 그림과 미디어**: 뷰어는 PPTX를 열 때 XML 파트만 모델로 읽고, 그림·미디어·글꼴·
  내장 패키지 같은 이진 파트는 해시와 길이를 구할 만큼만 한 번 풀고 버린다
  (`typeslides_pptx::read_deferred`). 덱의 자산 저장소에는 그 파트를 해시와 길이로만 등록하고, 처음
  읽을 때 패키지에서 다시 풀어 해시를 확인한다(`Assets::insert_released`). 브라우저는 받은 패키지
  바이트를 복사하지 않고 그대로 쓰고, 데스크톱은 파트를 읽을 때마다 패키지 파일을 다시 연다. 그래서 덱을
  연 뒤 미디어 파트의 바이트는 메모리에 남지 않는다. 동영상 파트는 슬라이드를 그리는 데 쓰지 않으므로
  편집을 몇 번 해도 풀지 않는다. 이렇게 등록한 파트도 보유량이 상한을 넘으면 다른 자산처럼 해제하고, 다음에 읽을 때 다시
  푼다. 통째로 불러오는 파트는 `loaded_part_bytes`를 넘으면 풀기 전에 거부하고, 저장소가 보유하는
  파일은 모두 합해 `loaded_bytes`를 넘지 않는다(`Assets::set_load_limit`). 연 뒤 파일이 바뀌면 해시가 달라지므로 그 파트는 쓰지 않는다. 덱과 그 검사 결과는 이진 파트까지 모두
  읽은 덱과 같다.

## 애니메이션과 화면 전환

- **타이밍**(`p:timing`)은 시간 노드 트리(`p:par`, `p:seq`, `p:excl`), 공통 시간 노드 속성(`p:cTn`),
  동작(`p:anim`, `p:animClr`, `p:animEffect`, `p:animMotion`, `p:animRot`, `p:animScale`, `p:cmd`,
  `p:set`, `p:audio`, `p:video`), 시작·끝 조건, 빌드 목록(`p:bldLst`)을 스키마 구조 그대로 표현한다.
  대상(`p:spTgt`)은 도형의 `NodeId`와 텍스트 범위를 담은 타입 링크다.
- 시간 노드는 모두 모델 요소다. 형제 사이의 순서가 재생 순서이기 때문이다. `presetClass`,
  `presetID`, `presetSubtype`이 있는 시간 노드가 애니메이션 효과다. 어떤 동작
  트리가 어떤 프리셋 효과인지는 PowerPoint 측정으로 만든 프리셋 효과 표가 정하고, 라이브러리의
  효과 컴포넌트는 이 표로 동작 트리를 만든다([components.md](components.md)).
- **화면 전환**(`p:transition`)은 ECMA-376의 전환 종류와 Microsoft 확장 전환(`p14` 전환,
  `p15:prstTrans`, 모핑 `p159:morph`)을 표현한다. 쓰기
  단계는 확장 전환과 `p14:dur`가 있는 전환을 PowerPoint가 저장하는 `mc:AlternateContent`와 대체 전환으로
  쓰고, 원문에 있는 다른 형태의 `mc:AlternateContent`는 그대로 쓴다([components.md](components.md)
  「화면 전환의 대체 전환」).

## 발표자 노트, 메모, 섹션, 프레젠테이션 정보

- **발표자 노트**: 슬라이드마다 발표자 노트 파트(`p:notes`)가 있고, 슬라이드 이미지와 본문 개체 틀은
  발표자 노트 마스터를 상속한다.
- **메모**: 레거시 메모(`p:cmLst`, 작성자 `p:cmAuthorLst`)와 최신 메모(`p188`, 답글 스레드)를 모두
  표현한다. 작성한 메모는 최신 메모 형식으로 쓴다. 레거시 메모는 가져온 덱의 메모를 보존하고 TSX로
  변환하기 위한 모델 요소다.
- **섹션**: 이름, GUID, 속한 슬라이드. 섹션이 있는 덱에서 모든 슬라이드가 순서대로 정확히 한 섹션에
  속해야 하는지는 PowerPoint 열기 검사로 확인하고, 확인되면 모델 검증 규칙으로 둔다.
- **사용자 지정 쇼**: 이름과 슬라이드 링크 목록.
- **프레젠테이션 정보**: 슬라이드 크기(`p:sldSz`), 발표자 노트 크기(`p:notesSz`), 첫 슬라이드
  번호, 쇼 설정(`p:showPr`), 인쇄 설정, 보기 설정(`p:viewPr`), 문서 속성(core, app, custom), 태그,
  사용자 지정 XML 파트, 포함 글꼴(`p:embeddedFontLst`), 수정 보호(`p:modifyVerifier`), 금칙
  처리(`p:kinsoku`).
- **저장 시각**: PowerPoint 16.114는 파일을 쓸 때마다 `docProps/core.xml`의 `dcterms:modified`를 그 시각으로 바꾸고
  `dc:creator`와 `dcterms:created`는 그대로 둔다(측정). TypeSlides가 저장하거나 내보내는 PPTX도 같다. 저장 시각은
  쓰는 쪽이 건네는 입력(`typeslides_pptx::SavedAt`, UTC 초 단위)이고, 건네지 않으면 바이트가 달라지지 않는다.
  - 덱을 PPTX로 쓸 때(`write_pptx_at`, `date_package`) `dcterms:created`가 없으면 같은 시각을 만든 시각으로도 적는다.
    문서 속성이 없는 덱에는 두 시각만 담은 파트를 만든다.
  - 연 패키지에 고친 곳만 쓸 때(`set_slide_ink`, `set_slides_hidden`, `date_zip`)는 `dcterms:modified`만 적는다. 다른 앱이
    만든 파일의 만든 시각은 알 수 없으므로 채우지 않는다. 고친 것이 없으면 시각도 적지 않는다.
  - 파트는 패키지의 관계로 찾는다. 핵심 속성으로 읽히지 않거나 1 MiB보다 크거나 패키지 밖을 가리키면 그대로 두고 나머지를
    쓴다. 디지털 서명이 이 파트를 서명했으면 시각을 적으면서 서명을 제거하고 알린다.
  - `cp:lastModifiedBy`와 `cp:revision`은 바꾸지 않는다. 저장한 사람으로 적을 이름을 정한 설정이 없고, 계정 이름은 쓰지 않는다.
- **스마트 태그**(`p:smartTags`): `r:id`는 스마트 태그 관계(`RelKind::SmartTags`)로 바이너리 덱 파일을
  가리킨다. 파일 내용은 PowerPoint 97-2003 바이너리 형식의 SmartTagStore11Container다(MS-OI29500
  2.1.1111). 이 문서는 관계 형식과 내용 형식을 적지 않으므로,
  `http://schemas.microsoft.com/office/2006/relationships/smartTags`와
  `application/vnd.ms-powerpoint.smartTags`를 쓰고, 파일은 `ppt/smartTags/`에 쓴다.
- **테마 변형**(`thm15:themeVariantLst`): 덱의 `theme_variants`가 변형 목록을 담는다. 쓰기는 PowerPoint의
  테마 파일(`Office Themes/*.thmx`)이 두는 형태대로 이 목록을 테마 변형 관리자 파트
  (`themeVariants/themeVariantManager.xml`, 루트 `thm15:themeVariantManager`, 내용 형식
  `application/vnd.ms-office.themeVariantManager+xml`)에 쓰고, 패키지 루트에서
  `http://schemas.microsoft.com/office/2011/relationships/themeVariants` 관계로 연결한다. Open XML SDK
  설명에는 이 루트가 없으므로 모델이 목록을 감싸는 루트 타입(`ThemeVariantManager`)을 직접 선언한다.
  변형마다 `r:id`는 관리자 파트의 테마 변형 관계(`RelKind::ThemeVariant`, 덱의 `theme_variant_rels`)로
  테마 관리자 덱 파일(`a:themeManager`)을 가리키고, 이 관계는 office document 관계 형식과 내용 형식
  `application/vnd.openxmlformats-officedocument.themeManager+xml`로 쓰며 파일은 `ppt/theme/`에 쓴다.
  읽기는 패키지 루트의 테마 변형 관계를 이 목록으로 읽고, 관리자 파트에 목록 밖의 내용이 있으면 파트를
  읽은 그대로 보존한다. 테마 관리자 파일의 자기 관계(테마, 축소판, 프레젠테이션)는 덱에 남지 않고 읽지
  못한 관계로 보고한다. 컴포넌트에서는 `Presentation`의 자식 `ThemeVariantList`로 쓴다.
  스마트 태그나 테마 변형을 담은 .pptx는 코퍼스에 없고, 둘을 함께 담은 TSX 덱 `testing/decks/deck-files`로
  PowerPoint의 동작을 측정한다(`testing/powerpoint-probes/deck-files`). PowerPoint for Mac 16.113.4는 이
  덱을 복구 요청 없이 열고, 저장할 때 스마트 태그 요소, 관계, 파일과 텍스트 런의 `smtId`를 모두 버린다.
  테마 변형도 관계, 관리자 파트, 테마 관리자 파일을 모두 버린다. PowerPoint가 변형이 있는 테마로 만든
  .pptx에도 변형 목록은 없고, 테마 파트의 확장 목록에 `thm15:themeFamily`(테마 이름, `id`, 적용한 변형의
  `vid`)만 남는다. 테마 변형 관리자는 응용 프로그램에 들어 있는 테마 파일만 담는 형태이고, 모델은 이
  형태를 담은 패키지를 쓰고 읽는다.

## 모르는 XML의 보존

**보존 조각(opaque fragment)**은 모델이 타입으로 읽지 않은 XML 하위 트리다. 원래 바이트와 그
하위 트리가 쓰는 네임스페이스 선언을 함께 저장하므로, 쓰기 단계가 접두사를 다시 선언해도 의미가
같다. 보존 조각은 슬롯 안에서 형제 사이의 원래 순서를 유지한다.

| 슬롯 | 보존하는 것 |
| --- | --- |
| 확장 목록(`extLst`) | 등급이 모델링이 아닌 URI의 `ext` |
| `mc:AlternateContent` | 모델이 타입으로 읽지 않은 `mc:Choice`와 `mc:Fallback` |
| 무시 가능 네임스페이스(`mc:Ignorable`) | 그 네임스페이스의 요소와 속성 |
| `xsd:any` | 스키마가 임의 요소를 허용하는 위치의 내용 |
| 보존 파트 | 모델이 모르는 파트의 내용 형식, 바이트, 관계 |

- **`mc:AlternateContent`**: 읽기는 필요한 네임스페이스를 모두 아는 첫 `mc:Choice`를 타입으로 읽고,
  나머지 선택지와 `mc:Fallback`은 보존 조각으로 둔다. 쓰기는 원래 순서대로 다시 쓴다. 타입으로 읽은
  선택지를 편집하면 나머지 선택지는 낡은 내용이 되므로 버린다. 대체 내용을 만드는 규칙이 있으면
  (화면 전환 대응 표) 새로 만든다.
- **보존 파트의 관계**는 파트 이름이 아니라 파트 식별로 연결한다. 쓰기 단계가 파트 이름을 바꿔도
  연결이 유지된다.
- **스키마 순서와 다른 자식 순서**(PowerPoint가 아닌 프로그램이 쓴 입력)는 읽은 순서를 그대로 기록하고,
  같은 노드를 편집하지 않으면 그 순서로 다시 쓴다. 노드를 편집하면 스키마 순서로 쓴다. 가져온 PPTX를
  TSX로 출력한 덱은 원문에서 다시 작성하는 덱이므로 모든 노드를 스키마 순서로 쓴다
  ([components.md](components.md) 「가져온 PPTX의 TSX」).
- **빠진 필수 속성이나 필수 요소**는 읽기를 멈추지 않고 읽기 발견 사항으로 기록한다. 모델 검증은 작성한
  원문에서만 이를 오류로 판정한다.
- **스키마가 허용하지 않는 위치의 요소**(잘못된 입력)는 가장 가까운 슬롯에 보존 조각으로 두고 읽기
  발견 사항으로 기록한다.
- **보존 조각은 PPTX를 읽었을 때만 생긴다.** 가져온 PPTX를 TSX로 변환하면 보존 조각마다 원래
  바이트를 덱 폴더의 `preserved/` 아래 파일로 쓰고, 파일의 SHA-256과 출처(원래 패키지, 파트, 슬롯
  위치)를 `preserved/manifest.json`에 기록한다. TSX에서는 기본 컴포넌트 `Preserved`가 이 파일을
  경로로 참조한다.
- **`Preserved`로 새 XML을 작성할 수 없다.** 모델 검증은 목록에 없는 파일, 해시가 목록과 다른 파일,
  커버리지 표에 행이 있는 네임스페이스의 내용을 담은 파일을 참조하는 `Preserved`를 거부한다. 스키마가
  있는 내용은 타입 있는 컴포넌트로만 작성하므로, 「PPTX로 표현할 수 없는 것은 작성할 수 없다」
  원칙이 유지된다.
- **스키마가 있는 네임스페이스의 내용은 보존 조각으로 남지 않는다.** [coverage.md](coverage.md)의
  코퍼스 왕복이 네임스페이스별 보존 조각 수를 세고, 커버리지 표에 행이 있는 네임스페이스에서 0건인지
  검사한다.
- **메모리**: 보존 조각과 보존 파트는 읽은 파일의 해당 바이트 이하를 보유하고, 덱을 닫으면 해제한다.

## 모델 검증

모델 검증은 노드 트리를 모델로 만든 뒤 실행하고, 오류를 원문 위치와 함께 돌려준다. 작성한 덱에서는
이 단계가 최종 판정이다.

| 검사 | 내용 |
| --- | --- |
| 단순 타입 제약 | XSD의 범위, 길이, 패턴과 합집합 타입의 구성원. registry가 속성과 단순 자식 요소(`a:tableStyleId`, `cdr:x`)의 값을 쓸 때 `typecore_model::facets` 표로 검사하고, 벗어난 값을 원문 위치와 함께 오류로 돌려준다. 표는 스키마 계열마다 하나씩 있고(공유하는 DrawingML 계열, PresentationML 계열) TypeCORE의 `tools/model-gen/facets.py`가 만든다. 프레젠테이션의 값은 두 표를 차례로 찾는 `PRESENTATION_FACETS`로 검사한다. Open XML SDK가 설명하는 속성은 SDK의 검증 규칙을 쓰고(전환형 XSD는 `a:CT_TextBulletSizePercent@val`을 퍼센트 문자열로만 정의하지만 PowerPoint와 SDK는 25000~400000의 정수로 쓴다), 나머지 속성은 ECMA-376 스키마의 패싯을 쓴다. 목록 타입(`xsd:list`) 속성은 공백으로 나눈 항목마다 검사한다. SDK가 정의 없이 이름만 쓰는 단순 타입(`cx:ST_AxisId`, `ask:ST_LineSketchSeed`)은 생성기가 [MS-ODRAWXML]과 SDK 생성 코드에서 옮겨 적은 기반 타입으로 검사한다. `c15:txfldGUID`는 두 출처 모두 `xsd:string`이라 검사할 패싯이 없다 |
| 가져온 패키지 | registry를 거치지 않는 패키지도 같은 검사를 받는다. `typeslides_pptx::check`가 타입이 있는 파트마다 속성과 단순 자식 요소를 같은 표로 검사하고, 차트 파트의 `c:f` 수식과 확장 차트 파트의 `cx:f`·`cx:nf` 수식을 파트가 관계로 가리키는 통합 문서의 시트와 셀 범위로 검사한다. `typeslides import`와 `typeslides check <in.pptx>`는 그 결과를 `value-range`와 `chart-range-outside` 진단으로 보고하고, 원문 위치 대신 파트 이름과 요소 경로를 적는다. 진단이 있어도 가져오기는 덱 폴더를 쓴다 |
| 링크 무결성 | 모든 타입 링크가 있는 노드나 자산을 가리킨다 |
| PowerPoint 제약 | 스키마가 검사하지 않고 PowerPoint가 요구하는 제약. 후보는 슬라이드 안 `p:cNvPr@id`의 유일성, 행마다 셀 수와 표 병합의 일관성, 섹션의 분할, 관계 대상과 내용 형식이다. 후보마다 PowerPoint 열기 검사로 복구가 일어나는지 확인한 뒤 규칙으로 둔다. 규칙으로 둔 것은 프리셋 도형의 조정값 목록(「도형과 기하」)과 관계 없는 슬라이드 이동이다. `r:id`가 비었거나 없는 `ppaction://hlinksldjump`(`?num=`만 담은 클립보드 형식 포함)이 있는 덱은 PowerPoint 16.114가 복구하겠느냐고 묻는다(`testing/powerpoint-probes/show-links`). 덱을 패키지로 조립할 때 거부하고 `reference-dangling`으로 보고한다 |
| 작성 원문 제약 | `Unknown` 토큰이 없고, 보존 조각의 출처는 `Preserved`가 참조하는 보존 파일뿐이다 |

[coverage.md](coverage.md)의 PowerPoint 열기 검사에서 복구를 일으킨 원인은 PowerPoint 제약에
규칙으로 추가한다. 규칙으로 추가한 원인은 그 뒤로 PowerPoint 없이 모델 검증에서 검출한다.
