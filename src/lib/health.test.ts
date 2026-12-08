import { describe, expect, it } from "vitest";
import { healthBadgeInfo } from "../components/RepoList";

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
