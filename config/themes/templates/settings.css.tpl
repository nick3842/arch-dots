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
.navigation-sidebar .nav-item {
  border-radius: 13px;
  margin: 2px 0;
  min-height: 40px;
  transition: background-color 180ms ease-out, box-shadow 180ms ease-out;
}
.nav-item image, .picked image:first-child {
  min-width: 28px;
  min-height: 28px;
  margin: 10px -6px;
  border-radius: 9px;
  color: {{secondary}};
  transition: color 140ms ease-out, background-color 180ms ease-out, box-shadow 180ms ease-out;
}
.navigation-sidebar .nav-item:selected {
  background-color: {{panel}};
  background-image: linear-gradient(105deg, {{selected}}, alpha({{accent}}, 0.05));
  box-shadow: inset 0 0 0 1px alpha({{accent}}, 0.24);
  color: {{foreground}};
  font-weight: 700;
}
.nav-item:selected image {
  color: {{background}};
  background-color: {{accent}};
  box-shadow: 0 2px 10px alpha({{accent}}, 0.28);
}
.boxed-list .picked {
  background-image: linear-gradient(100deg, alpha({{accent}}, 0.12), transparent 75%);
  color: {{accent}};
  font-weight: 600;
}
.picked image:first-child {
  background-color: {{selected}};
  color: {{accent}};
  border-radius: 50%;
}
.preview { border-radius: 16px; }
.preview .shade { background: linear-gradient(0deg, rgba(7,12,22,0.85), transparent 95%); }
.preview label { color: white; }
.preview .caption-heading { color: {{accent}}; letter-spacing: 1.4px; font-size: 11px; }
.numeric, .keycap { font-feature-settings: 'tnum'; color: {{accent}}; }
.keycap { font-size: 13px; font-weight: 600; }
.boxed-list { border-radius: 14px; }
