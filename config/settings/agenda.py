"""Read enabled GNOME Calendar sources, including Google calendars synced by GOA."""
from datetime import datetime, timedelta, time

import gi

gi.require_version('ECal', '2.0')
gi.require_version('EDataServer', '1.2')
gi.require_version('ICalGLib', '4.0')
gi.require_version('Goa', '1.0')
from gi.repository import ECal, EDataServer, Goa, GLib, ICalGLib


def upcoming(cancel):
    now = datetime.now()
    tomorrow = now.date() + timedelta(days=1)
    stop = datetime.combine(tomorrow + timedelta(days=1), time.min)
    events, google, errors = query(cancel, now, stop, False)
    return sorted(events)[:4], google, errors


def query(cancel, now, stop, calendar):
    zone = ICalGLib.Timezone.get_builtin_timezone(GLib.TimeZone.new_local().get_identifier())
    zone = zone or ICalGLib.Timezone.get_utc_timezone()
    events = {} if calendar else []
    errors = False

    def collect(component, start, end, *_):
        if component.get_status() == ICalGLib.PropertyStatus.CANCELLED:
            return True
        begin, finish = local(start, zone), local(end, zone)
        summary = component.get_summary() or 'Busy'
        if calendar:
            uid = source.get_uid() + ':' + component.get_uid()
            rid = component.get_recurrenceid()
            if rid and not rid.is_null_time():
                uid += ':' + rid.as_ical_string()
            # End is exclusive. Keep instantaneous appointments on their start day.
            day = max(begin.date(), now.date())
            while day < stop.date() and (day == begin.date() or datetime.combine(day, time.min) < finish):
                when = 'All day'
                if not start.is_date():
                    left = begin.strftime('%H:%M') if day == begin.date() else '00:00'
                    right = finish.strftime('%H:%M') if day == finish.date() else '24:00'
                    when = left if begin == finish else f'{left} – {right}'
                events.setdefault(day.isoformat(), []).append({
                    'time': when, 'title': summary, 'source': source.get_display_name(), 'uid': uid,
                })
                day += timedelta(days=1)
        else:
            event = agenda_entry(begin, finish, start.is_date(), summary, now)
            if event:
                events.append(event)
        return not cancel.is_cancelled()

    registry = EDataServer.SourceRegistry.new_sync(cancel)
    key = EDataServer.SOURCE_EXTENSION_CALENDAR
    for source in registry.list_enabled(key):
        if not source.get_extension(key).get_selected():
            continue
        try:
            # EDS uses unsigned -1 for immediate access to its offline cache.
            client = ECal.Client.connect_sync(source, ECal.ClientSourceType.EVENTS, GLib.MAXUINT, cancel)
            client.set_default_timezone(zone)
            client.generate_instances_sync(int(now.timestamp()), int(stop.timestamp()), cancel, collect, None)
        except GLib.Error:
            if cancel.is_cancelled():
                raise
            errors = True
    if calendar:
        for entries in events.values():
            entries.sort(key=lambda e: (e['time'] != 'All day', e['time'], e['title']))
    try:
        accounts = Goa.Client.new_sync(cancel).get_accounts()
        google = any(o.get_account().get_provider_type() == 'google' and o.get_calendar() for o in accounts)
    except GLib.Error:
        if not calendar or cancel.is_cancelled():
            raise
        google, errors = False, True
    return events, google, errors


def local(t, zone):
    if t.is_date():
        return datetime(t.get_year(), t.get_month(), t.get_day())
    return datetime.fromtimestamp(t.as_timet_with_zone(t.get_timezone() or zone))


def agenda_entry(begin, finish, all_day, summary, now):
    tomorrow = now.date() + timedelta(days=1)
    if finish <= now or begin.date() > tomorrow:
        return None
    day = 'Tomorrow' if begin.date() == tomorrow else 'Today'
    if all_day:
        when = f'{day} · All day'
    elif begin <= now:
        when = f'Now · until {finish:%H:%M}' if finish.date() == now.date() else 'In progress'
    else:
        when = f'{day} · {begin:%H:%M}'
    return begin, when, summary


def open_editor(date, action):
    import gettext
    import subprocess
    import time as clock

    # GNOME Calendar parses dates with EDS's translated strptime format.
    stamp = datetime.fromisoformat(date).strftime(gettext.dgettext('evolution-data-server', '%m/%d/%Y'))
    child = subprocess.Popen(['gnome-calendar', '--date', stamp])
    if action == 'day':
        return

    bus = Gio.bus_get_sync(Gio.BusType.SESSION)
    path = '/org/gnome/Calendar/window'

    def call(target, interface, method, args=None):
        return bus.call_sync('org.gnome.Calendar', target, interface, method, args, None,
                             Gio.DBusCallFlags.NO_AUTO_START, 2000, None).unpack()

    # First launch exports the window asynchronously; subsequent invocations
    # exit once the running application has processed --date.
    for _ in range(60):
        clock.sleep(0.1)
        if child.poll():
            break
        try:
            xml, = call(path, 'org.freedesktop.DBus.Introspectable', 'Introspect')
        except GLib.Error:
            continue
        for node in Gio.DBusNodeInfo.new_for_xml(xml).nodes:
            target = path + '/' + node.path
            names, = call(target, 'org.gtk.Actions', 'List')
            if 'new-event' in names:
                args = ('new-event', []) if action == 'new' else (
                    'open-event', [GLib.Variant('s', action)])
                call(target if action == 'new' else '/org/gnome/Calendar',
                     'org.gtk.Actions', 'Activate', GLib.Variant('(sava{sv})', (*args, {})))
                return
    raise RuntimeError('GNOME Calendar editor unavailable')


if __name__ == '__main__':
    import json
    import sys
    from gi.repository import Gio
    if len(sys.argv) == 4 and sys.argv[1] == '--open':
        open_editor(sys.argv[2], sys.argv[3])
        sys.exit()
    if len(sys.argv) == 4 and sys.argv[1] == '--range':
        events, connected, failed = query(Gio.Cancellable(), datetime.fromisoformat(sys.argv[2]),
                                          datetime.fromisoformat(sys.argv[3]), True)
    else:
        entries, connected, failed = upcoming(Gio.Cancellable())
        events = [(when, summary, start.date().isoformat()) for start, when, summary in entries]
    print(json.dumps({'events': events, 'google': connected, 'errors': failed}))
