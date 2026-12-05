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
