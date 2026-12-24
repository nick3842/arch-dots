{
  "logo": {
    "type": "file",
    "position": "auto",
    "source": "~/.local/state/themes/current/fastfetch.txt",
    "color": {
      "1": "{{foreground}}", "2": "{{accent}}", "3": "#ffa9cc",
      "4": "#fa579b", "5": "#c086ff", "6": "#619dff",
      "7": "#45e5c1", "8": "#ffe570", "9": "#ff9973"
    },
    "padding": { "left": 1, "right": 3 }
  },
  "display": {
    "separator": "  ",
    "color": { "keys": "{{accent}}", "title": "{{accent}}", "output": "{{foreground}}" }
  },
  "modules": [
    "break",
    "title",
    { "type": "os", "key": "System  " },
    { "type": "cpu", "key": "Chip    ", "format": "{name} · {cores-logical} cores" },
    { "type": "wm", "key": "Desktop ", "format": "{pretty-name} {version}" },
    { "type": "shell", "key": "Shell   ", "format": "{pretty-name} {version}" },
    { "type": "memory", "key": "Memory  ", "format": "{used} / {total}" },
    { "type": "uptime", "key": "Uptime  " }
  ]
}
