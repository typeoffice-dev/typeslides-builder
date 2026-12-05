// slideglance: imported
// A legacy comment is preserved content, which an authored module does not import: it is
// kept in this module, checked with the imported profile.
import { LegacyComment } from "@typeslides/components/preserved";

export function PlanComment() {
  return (
    <LegacyComment author="박서연" created="2026-09-30T15:00:00.000" pos={{ x: 10, y: 10 }}>
      주기 단계 이름을 확정해 주세요.
    </LegacyComment>
  );
}
