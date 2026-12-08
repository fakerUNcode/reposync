import React, { useEffect, useRef, useState } from "react";
import type { SyncPlanItem } from "../types/repo";

interface DryRunDialogProps {
  open: boolean;
  mode: "arrive" | "leave";
  items: SyncPlanItem[];
  executing: boolean;
  onClose: () => void;
  onConfirmArrive: () => Promise<void>;
  onConfirmLeave: (messagesByPath: Record<string, string>) => Promise<void>;
}

/**
 * 原生 <dialog> 模态框（严格遵循 modern-web-guidance: dialog）：
 * - 使用 showModal() 打开，不手写 role="dialog"/aria-modal/focus trap；
 * - 关闭监听中重置 returnValue；
 * - 为不支持 closedby 的浏览器按需提供点击外部关闭降级。
 */
export const DryRunDialog: React.FC<DryRunDialogProps> = ({
  open,
  mode,
  items,
  executing,
  onClose,
  onConfirmArrive,
  onConfirmLeave,
}) => {
  const dialogRef = useRef<HTMLDialogElement | null>(null);
  const [messages, setMessages] = useState<Record<string, string>>({});

  useEffect(() => {
    const initial: Record<string, string> = {};
    for (const item of items) {
      if (item.suggestedCommitMessage) {
        initial[item.repoPath] = item.suggestedCommitMessage;
      }
    }
    setMessages(initial);
  }, [items]);

  useEffect(() => {
    const dlg = dialogRef.current;
    if (!dlg) return;

    if (open && !dlg.open) {
      dlg.showModal();
    } else if (!open && dlg.open) {
      dlg.close();
    }
  }, [open]);

  useEffect(() => {
    const dlg = dialogRef.current;
    if (!dlg) return;

    const handleClose = () => {
      dlg.returnValue = "";
      onClose();
    };
    dlg.addEventListener("close", handleClose);

    // closedby="any" 渐进降级（仅当原生不支持时绑定 pointerdown/pointerup）
    let cleanupFallback: (() => void) | undefined;
    if (!("closedBy" in HTMLDialogElement.prototype)) {
      let pressedOutside = false;
      const isOutside = (e: PointerEvent) => {
        const r = dlg.getBoundingClientRect();
        return e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom;
      };
      const onDown = (e: PointerEvent) => {
        pressedOutside = isOutside(e);
      };
      const onUp = (e: PointerEvent) => {
        if (pressedOutside && isOutside(e) && !executing) dlg.close();
      };
      dlg.addEventListener("pointerdown", onDown);
      dlg.addEventListener("pointerup", onUp);
      cleanupFallback = () => {
        dlg.removeEventListener("pointerdown", onDown);
        dlg.removeEventListener("pointerup", onUp);
      };
    }

    return () => {
      dlg.removeEventListener("close", handleClose);
      cleanupFallback?.();
    };
  }, [onClose, executing]);

  const safeItems = items.filter((i) => i.safe);
  const title =
    mode === "arrive"
      ? "切机到达 Dry-Run 执行计划（一键快进与对齐）"
      : "切机离开 Dry-Run 执行计划（按 Skill 规范上云）";

  return (
    <dialog
      ref={dialogRef}
      aria-labelledby="dryrun-dialog-title"
      {...({ closedby: "any" } as Record<string, string>)}
    >
      <div className="dialog-head">
        <h1 id="dryrun-dialog-title" className="dialog-title">
          {title}
        </h1>
        <button
          type="button"
          className="btn btn-sm"
          disabled={executing}
          onClick={() => dialogRef.current?.close()}
        >
          关闭
        </button>
      </div>

      <div className="dialog-body">
        {items.length === 0 ? (
          <p style={{ margin: 0, color: "var(--ink-secondary)" }}>
            {mode === "arrive"
              ? "所有仓库均已处于最新状态，无需快进拉取或分支对齐。"
              : "所有自有仓库工作区均干净且已同步，可放心切换至另一台电脑。"}
          </p>
        ) : (
          items.map((item) => (
            <div key={item.repoPath} className="panel-card" style={{ padding: 12 }}>
              <div className="panel-heading">
                <span>{item.repoName}</span>
                <span className="status-badge" data-tone={item.safe ? "ff" : "danger"}>
                  {item.safe ? item.plannedAction : "跳过 / 已拦截"}
                </span>
              </div>
              <div style={{ fontSize: 12, color: "var(--ink-secondary)" }}>{item.reason}</div>
              {mode === "leave" && item.safe && (
                <input
                  type="text"
                  className="text-input"
                  value={messages[item.repoPath] ?? ""}
                  onChange={(e) =>
                    setMessages((prev) => ({ ...prev, [item.repoPath]: e.target.value }))
                  }
                  placeholder="输入 Commit / PR 标题"
                />
              )}
            </div>
          ))
        )}
      </div>

      <div className="dialog-foot">
        <button
          type="button"
          className="btn"
          autoFocus
          disabled={executing}
          onClick={() => dialogRef.current?.close()}
        >
          取消
        </button>
        {safeItems.length > 0 && (
          <button
            type="button"
            className="btn btn-primary"
            disabled={executing}
            onClick={() => {
              if (mode === "arrive") {
                void onConfirmArrive();
              } else {
                void onConfirmLeave(messages);
              }
            }}
          >
            {executing
              ? "正在执行..."
              : mode === "arrive"
                ? `确认执行 ${safeItems.length} 项安全同步`
                : `确认按规范推送并合并 ${safeItems.length} 个仓库`}
          </button>
        )}
      </div>
    </dialog>
  );
};
