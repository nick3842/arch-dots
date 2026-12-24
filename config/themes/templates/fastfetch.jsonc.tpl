{
  "logo": {
    "source": "arch_small",
    "color": { "1": "{{accent}}", "2": "{{color4}}" },
    "padding": { "left": 1, "right": 3 }
  },
  "display": {
    "separator": "  ",
    "color": { "keys": "{{accent}}", "title": "{{accent}}", "output": "{{foreground}}" }
  },
  "modules": [
    "title",
    { "type": "os", "key": "System  " },
    { "type": "cpu", "key": "Chip    ", "format": "{name} · {cores-logical} cores" },
    { "type": "wm", "key": "Desktop ", "format": "{pretty-name} {version}" },
    { "type": "shell", "key": "Shell   ", "format": "{pretty-name} {version}" },
    { "type": "memory", "key": "Memory  ", "format": "{used} / {total}" },
    { "type": "uptime", "key": "Uptime  " }
  ]
}
