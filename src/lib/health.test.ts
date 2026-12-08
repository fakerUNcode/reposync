import { describe, expect, it } from "vitest";
import { healthBadgeInfo } from "../components/RepoList";
import { skillBadgeInfo } from "../components/SkillsPanel";

describe("healthBadgeInfo", () => {
  it("maps every RepoHealth state to an explicit Chinese label and semantic tone", () => {
    expect(healthBadgeInfo("synced")).toEqual({ label: "已同步", tone: "synced" });
    expect(healthBadgeInfo("fast_forwardable").tone).toBe("ff");
    expect(healthBadgeInfo("squash_diverged").tone).toBe("ff");
    expect(healthBadgeInfo("local_dirty").tone).toBe("warn");
    expect(healthBadgeInfo("both_changed").tone).toBe("danger");
    expect(healthBadgeInfo("guardrail_blocked").tone).toBe("danger");
    expect(healthBadgeInfo("upstream_only").tone).toBe("neutral");
  });
});

describe("skillBadgeInfo", () => {
  it("maps every SkillStatus state to a clear Chinese label and tone", () => {
    expect(skillBadgeInfo("up_to_date")).toEqual({ label: "已是最新", tone: "synced" });
    expect(skillBadgeInfo("update_available").tone).toBe("ff");
    expect(skillBadgeInfo("skipped_dirty").tone).toBe("warn");
    expect(skillBadgeInfo("local_static").tone).toBe("neutral");
    expect(skillBadgeInfo("attention").tone).toBe("danger");
  });
});
