"""Hyprland preferences shared with hyprland.lua."""

import json
import os
from pathlib import Path
import re
import subprocess
from tempfile import NamedTemporaryFile
from time import monotonic, sleep


_PATH = Path(os.getenv('XDG_CONFIG_HOME') or Path.home() / '.config') / 'hypr/preferences.conf'
_DEFAULTS = {
    'repeat_delay': 250, 'repeat_rate': 40, 'natural_scroll': True,
    'tap_to_click': True, 'scroll_factor': 0.6, 'caps_ctrl': True,
    'gaps_in': 6, 'gaps_out': 12, 'rounding': 14, 'animations': True, 'scale': 2,
}
_LIMITS = {
    'repeat_delay': (100, 1000), 'repeat_rate': (1, 100), 'scroll_factor': (0.1, 3),
    'gaps_in': (0, 50), 'gaps_out': (0, 50), 'rounding': (0, 50),
    # Only these scales divide both dimensions of the 3456x2234 Apple panel.
    'scale': (1, 2),
}


def _validate(key, value):
    if not isinstance(key, str) or key not in _DEFAULTS:
        raise ValueError(f'Unknown setting: {key}')
    if key not in _LIMITS:
        if type(value) is not bool:
            raise ValueError(f'{key} must be a boolean')
        return value
    low, high = _LIMITS[key]
    if type(value) not in (int, float) or not low <= value <= high:
        raise ValueError(f'{key} must be between {low} and {high}')
    if key == 'scroll_factor':
        return float(value)
    if value != int(value):
        raise ValueError(f'{key} must be a whole number')
    return int(value)


def _load():
    try:
        return _PATH.read_bytes()
    except FileNotFoundError:
        return None
    except OSError as error:
        raise RuntimeError(f'Cannot read preferences: {error}') from error


def _parse(data):
    prefs = _DEFAULTS.copy()
    for key, text in re.findall(r'^([a-z_]+)=([0-9.]+)$', (data or b'').decode('ascii', 'replace'), re.M):
        try:
            value = float(text)
            prefs[key] = _validate(key, value if key in _LIMITS else value != 0)
        except ValueError:
            continue
    return prefs


def read():
    return _parse(_load())


def _store(data):
    try:
        if data is None:
            _PATH.unlink(missing_ok=True)
            return
        _PATH.parent.mkdir(parents=True, exist_ok=True)
        tmp = NamedTemporaryFile(dir=_PATH.parent, delete=False)
        try:
            with tmp:
                tmp.write(data)
            os.replace(tmp.name, _PATH)
        except OSError:
            Path(tmp.name).unlink(missing_ok=True)
            raise
    except OSError as error:
        raise RuntimeError(f'Cannot save preferences: {error}') from error


def _hyprctl(*args):
    try:
        result = subprocess.run(['hyprctl', *args], capture_output=True, text=True, timeout=4)
    except (OSError, subprocess.TimeoutExpired) as error:
        raise RuntimeError(f'Cannot contact Hyprland: {error}') from error
    if result.returncode:
        raise RuntimeError(result.stderr.strip() or result.stdout.strip() or 'hyprctl failed')
    return result.stdout.strip()


def _apply(scale):
    reply = _hyprctl('reload')
    if reply != 'ok':
        raise RuntimeError(reply or 'Hyprland reload failed')
    errors = _hyprctl('configerrors')
    if errors:
        raise RuntimeError(errors)
    if scale is None:
        return
    # Monitor rules can be scheduled for the next frame after reload returns.
    deadline = monotonic() + 1
    while True:
        try:
            monitors = json.loads(_hyprctl('-j', 'monitors'))
        except json.JSONDecodeError as error:
            raise RuntimeError('Cannot read Hyprland monitors') from error
        if any(m['name'] == 'eDP-1' and m['scale'] == scale for m in monitors):
            return
        if monotonic() >= deadline:
            raise RuntimeError(f'Could not apply scale {scale} to eDP-1')
        sleep(0.05)


def _update(key=None, value=None):
    original = _load()
    prefs = _parse(original)
    old_scale = prefs['scale']
    if key is None:
        prefs = _DEFAULTS
    else:
        prefs[key] = value
    data = ''.join(f'{k}={int(v) if isinstance(v, bool) else v}\n'
                   for k, v in prefs.items() if v != _DEFAULTS[k]).encode() or None
    if data == original:
        return
    scale_changed = old_scale != prefs['scale']
    _store(data)
    try:
        _apply(prefs['scale'] if scale_changed else None)
    except RuntimeError as error:
        try:
            _store(original)
            _apply(old_scale if scale_changed else None)
        except RuntimeError as rollback:
            raise RuntimeError(f'{error}; rollback failed: {rollback}') from error
        raise


def set_value(key, value):
    _update(key, _validate(key, value))


def reset():
    _update()
