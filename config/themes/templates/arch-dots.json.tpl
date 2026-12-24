{
  "name": "arch-dots",
  "vars": {
    "bg": "{{background}}", "fg": "{{foreground}}", "highlight": "{{accent}}",
    "secondary": "{{secondary}}", "faint": "{{faint}}", "panel": "{{panel}}",
    "red": "{{color1}}", "green": "{{color2}}", "gold": "{{color3}}",
    "blue": "{{color4}}", "purple": "{{color5}}", "cyan": "{{color6}}"
  },
  "terminal": {
    "background": "bg", "foreground": "fg", "cursor": "{{cursor}}",
    "chrome": "bg", "widget": "panel",
    "ansi": [
      "{{color0}}", "red", "green", "gold", "blue", "purple", "cyan", "{{color7}}",
      "{{color8}}", "{{color9}}", "{{color10}}", "{{color11}}", "{{color12}}", "{{color13}}", "{{color14}}", "{{color15}}"
    ]
  },
  "export": { "pageBg": "bg", "cardBg": "panel", "infoBg": "{{pending}}" },
  "colors": {
    "accent": "highlight", "border": "blue", "borderAccent": "highlight", "borderMuted": "{{muted}}",
    "success": "green", "error": "red", "warning": "gold", "muted": "secondary", "dim": "faint",
    "text": "fg", "assistantMessageText": "fg", "thinkingText": "secondary", "userMessageText": "fg",
    "customMessageText": "fg", "customMessageLabel": "purple", "toolTitle": "highlight", "toolOutput": "fg",
    "mdHeading": "highlight", "mdLink": "blue", "mdExtensionLink": "cyan", "mdLinkUrl": "secondary",
    "mdCode": "gold", "mdCodeBlock": "fg", "mdCodeBlockBorder": "faint", "mdQuote": "secondary",
    "mdQuoteBorder": "blue", "mdHr": "faint", "mdListBullet": "highlight",
    "toolDiffAdded": "green", "toolDiffRemoved": "red", "toolDiffContext": "secondary",
    "syntaxComment": "secondary", "syntaxKeyword": "purple", "syntaxFunction": "blue", "syntaxVariable": "fg",
    "syntaxString": "green", "syntaxNumber": "gold", "syntaxType": "cyan", "syntaxOperator": "highlight",
    "syntaxPunctuation": "secondary", "thinkingOff": "faint", "thinkingMinimal": "secondary",
    "thinkingLow": "green", "thinkingMedium": "cyan", "thinkingHigh": "blue", "thinkingXhigh": "purple",
    "thinkingMax": "{{color13}}", "thinkingPersistent": "highlight", "bashMode": "green", "pythonMode": "gold", "btwMode": "cyan",
    "statusLineSep": "faint", "statusLineModel": "highlight", "statusLinePath": "blue", "statusLineGitClean": "green",
    "statusLineGitDirty": "gold", "statusLineContext": "cyan", "statusLineSpend": "gold", "statusLineStaged": "green",
    "statusLineDirty": "gold", "statusLineUntracked": "purple", "statusLineOutput": "secondary", "statusLineCost": "gold",
    "statusLineSubagents": "purple", "subagent1": "blue", "subagent2": "green", "subagent3": "purple",
    "subagent4": "gold", "subagent5": "cyan", "subagent6": "red",
    "selectedBg": "{{selected}}", "userMessageBg": "panel", "customMessageBg": "panel",
    "toolPendingBg": "{{pending}}", "toolSuccessBg": "{{positive}}", "toolErrorBg": "{{negative}}", "statusLineBg": "bg"
  }
}
