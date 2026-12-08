import React from "react";

interface SwitchControlProps {
  id?: string;
  checked: boolean;
  disabled?: boolean;
  ariaLabel: string;
  onChange: (next: boolean) => void;
}

/**
 * 无障碍开关控件：使用原生 HTML `switch` 属性，并在 Chromium/WebView2 下通过
 * .apple-switch 提供一致的 Apple 胶囊开关外观与 3:1 高对比度键盘焦点环。
 */
export const SwitchControl: React.FC<SwitchControlProps> = ({
  id,
  checked,
  disabled,
  ariaLabel,
  onChange,
}) => {
  return (
    <input
      id={id}
      type="checkbox"
      role="switch"
      aria-label={ariaLabel}
      aria-checked={checked}
      checked={checked}
      disabled={disabled}
      className="apple-switch"
      {...({ switch: "" } as Record<string, string>)}
      onChange={(e) => onChange(e.target.checked)}
    />
  );
};
