@define-color base {{background}};
@define-color ink {{foreground}};
@define-color ice {{accent}};
@define-color edge {{muted}};

window { background-color: @base; color: @ink; }
frame.background {
  margin-top: 180px;
  background: alpha(@base, 0.94);
  border: 1px solid alpha(@ink, 0.24);
  border-radius: 24px;
  box-shadow: 0 12px 42px alpha(black, 0.28);
  padding: 18px 22px;
}
frame.background + frame.background {
  margin-top: 74px;
  background: transparent;
  box-shadow: none;
  padding: 0;
  border: none;
  font-family: 'JetBrainsMono Nerd Font';
  font-size: 22px;
  font-weight: bold;
  text-shadow: 0 2px 8px alpha(black, 0.65);
}
grid > label:first-child { color: @ice; font-size: 22px; }
button, entry, passwordentry, combobox button {
  background: alpha(@ink, 0.08);
  color: @ink;
  border: 1px solid alpha(@ink, 0.14);
  border-radius: 12px;
  padding: 8px 14px;
  box-shadow: none;
  text-shadow: none;
}
entry:focus-within, passwordentry:focus-within { border-color: @ice; outline: none; }
button:hover { background: @edge; }
button.suggested-action { background: @ice; color: @base; font-weight: bold; min-width: 90px; }
button.suggested-action:hover { background: @ink; }
button.destructive-action { background: alpha(@base, 0.9); color: @ink; margin-bottom: 22px; }
button.destructive-action:hover { color: {{color1}}; }
