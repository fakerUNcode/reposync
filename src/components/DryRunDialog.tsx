import React, { useEffect, useRef, useState } from "react";
import type { SyncPlanItem } from "../types/repo";

export type SyncModalMode = "smart" | "arrive" | "leave";

interface DryRunDialogProps {
  open: boolean;
  mode: SyncModalMode;
  items: SyncPlanItem[];
  executing: boolean;
  onClose: () => void;
  onConfirmSmart: (messagesByPath: Record<string, string>) => Promise<void>;
  onConfirmArrive: () => Promise<void>;
  onConfirmLeave: (messagesByPath: Record<string, string>) => Promise<void>;
}

/**
 * 原生 <dialog> 液态玻璃模态框（遵循 modern-web-guidance: dialog）：
 * - showModal() 打开，无冗余 role="dialog"/aria-modal；
 * - 执行期间拦截 cancel/关闭防止误中断批量操作；
 * - 关闭监听中重置 returnValue。
 */
export const DryRunDialog: React.FC<DryRunDialogProps> = ({
  open,
  mode,
  items,
  executing,
  onClose,
  onConfirmSmart,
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

    const handleCancel = (e: Event) => {
      if (executing) e.preventDefault();
    };
    const handleClose = () => {
      dlg.returnValue = "";
      onClose();
    };
    dlg.addEventListener("cancel", handleCancel);
    dlg.addEventListener("close", handleClose);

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
      dlg.removeEventListener("cancel", handleCancel);
      dlg.removeEventListener("close", handleClose);
      cleanupFallback?.();
    };
  }, [onClose, executing]);

  const safeItems = items.filter((i) => i.safe);
  const title =
    mode === "smart"
      ? "一键智能同步全部（Dry-Run 预览）"
      : mode === "arrive"
        ? "仅安全快进拉取与对齐（Dry-Run 预览）"
        : "仅按 Skill 规范上云（Dry-Run 预览）";

  const badgeTone = (item: SyncPlanItem) => {
    if (!item.safe) return "danger";
    if (item.category === "push") return "warn";
    return "ff";
  };

  return (
    <dialog
      ref={dialogRef}
      aria-labelledby="dryrun-dialog-title"
      {...({ closedby: executing ? "none" : "any" } as Record<string, string>)}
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
            所有受控仓库与全局 Skill 均已处于最新同步状态，无需任何操作。
          </p>
        ) : (
          items.map((item) => (
            <div key={`${item.category}-${item.repoPath}`} className="panel-card" style={{ padding: 12 }}>
              <div className="panel-heading">
                <span>{item.repoName}</span>
                <span className="status-badge" data-tone={badgeTone(item)}>
                  {item.safe ? item.plannedAction : "自动跳过保护"}
                </span>
              </div>
              <div style={{ fontSize: 12, color: "var(--ink-secondary)" }}>{item.reason}</div>
              {item.safe && item.category === "push" && (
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
              if (mode === "smart") {
                void onConfirmSmart(messages);
              } else if (mode === "arrive") {
                void onConfirmArrive();
              } else {
                void onConfirmLeave(messages);
              }
            }}
          >
            {executing ? "正在顺序执行同步..." : `确认一键执行 ${safeItems.length} 项安全同步`}
          </button>
        )}
      </div>
    </dialog>
  );
};
