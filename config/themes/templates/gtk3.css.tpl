menu, popover, .context-menu, treeview header button {
  background: @theme_bg_color;
  color: @theme_fg_color;
  border-color: @borders;
}
menuitem:hover, menubar > menuitem:hover {
  background: @dots_hover;
  color: @dots_accent;
}
.thunar toolbar { padding: 7px 9px; }
.thunar toolbar button { border-radius: 9px; padding: 5px; }
.thunar toolbar entry { min-height: 26px; }
.thunar .sidebar .view, .thunar .sidebar treeview, .thunar .sidebar {
  background: @theme_bg_color;
  color: @theme_fg_color;
}
.thunar .sidebar treeview { padding: 4px; }
.thunar .sidebar treeview:hover, .thunar .sidebar treeview:backdrop:hover { color: @dots_accent; }
.thunar .sidebar .view:backdrop { background: @theme_bg_color; }
.thunar .sidebar .view:selected:backdrop { background: @dots_hover; color: @dots_accent; }
.thunar .sidebar treeview:selected, .thunar .sidebar .view:selected {
  background: @dots_hover;
  color: @dots_accent;
}
.thunar statusbar { color: @dots_secondary; padding: 3px 8px; }
.thunar iconview:selected { border-radius: 8px; }
