window { --window-bg-color: {{background}}; --window-fg-color: {{foreground}};
  --headerbar-bg-color: {{background}}; --headerbar-backdrop-color: {{background}};
  --headerbar-fg-color: {{foreground}}; --sidebar-bg-color: {{panel}};
  --sidebar-backdrop-color: {{panel}}; --sidebar-fg-color: {{foreground}};
  --accent-color: {{accent}}; --accent-bg-color: {{accent}}; --accent-fg-color: {{background}};
  --card-bg-color: {{panel}}; --card-fg-color: {{foreground}};
  --popover-bg-color: {{panel}}; --popover-fg-color: {{foreground}};
  --dialog-bg-color: {{panel}}; --dialog-fg-color: {{foreground}};
}
.navigation-sidebar { padding: 0; }
.navigation-sidebar .nav-item { border-radius: 10px; margin: 2px 0; min-height: 40px; }
.nav-item image { color: {{secondary}}; }
.navigation-sidebar .nav-item:selected { background-color: {{selected}}; color: {{accent}}; }
.nav-item:selected image, .picked image:first-child { color: {{accent}}; }
.preview { border-radius: 16px; }
.preview .shade { background: linear-gradient(0deg, rgba(7,12,22,0.85), transparent 95%); }
.preview label { color: white; }
.preview .caption-heading { color: {{accent}}; letter-spacing: 1.4px; font-size: 11px; }
.numeric, .keycap { font-feature-settings: 'tnum'; color: {{accent}}; }
.keycap { font-size: 13px; font-weight: 600; }
.boxed-list { border-radius: 14px; }
