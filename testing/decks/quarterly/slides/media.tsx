import { P, Picture, R, Slide, TextBox, Title } from "@typeslides/components";

export default function Media() {
  return (
    <Slide layout="title-content" key="media">
      <Title>그림과 링크</Title>
      <Picture key="logo" src="img/logo.png" geometry="rect" descr="SlideGlance 로고"
               frame={{ x: "2cm", y: "5cm", width: "5cm", height: "5cm" }} />
      <TextBox key="links" frame={{ x: "9cm", y: "5cm", width: "20cm", height: "4cm" }}
               fill={{ scheme: "lt2" }} line={{ width: "1pt", color: { scheme: "accent1" }, dash: "dash" }}>
        <P align="left" bullet="•">
          <R href="https://github.com/SlideGlance/slideglance2" color={{ scheme: "hlink" }} underline>저장소</R>
        </P>
        <P align="left" bullet="•">
          <R href="slide:cover" font={{ latin: "Calibri", ea: "맑은 고딕" }} size="20pt">표지로</R>
        </P>
      </TextBox>
      <Picture key="clip" src="img/logo.png" video="media/clip.mp4" descr="분기 소개 영상"
               frame={{ x: "9cm", y: "10cm", width: "8cm", height: "4.5cm" }} />
      <Picture key="tone" src="img/logo.png" audio={{ src: "media/tone.mp3", duration: 1.044 }} descr="알림음"
               frame={{ x: "18cm", y: "10cm", width: "1.5cm", height: "1.5cm" }} />
    </Slide>
  );
}
