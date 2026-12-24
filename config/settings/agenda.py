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
    zone = ICalGLib.Timezone.get_builtin_timezone(GLib.TimeZone.new_local().get_identifier())
    zone = zone or ICalGLib.Timezone.get_utc_timezone()
    events = []
    errors = False

    def collect(component, start, end, *_):
        event = agenda_entry(component, start, end, now, zone)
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
    accounts = Goa.Client.new_sync(cancel).get_accounts()
    google = any(o.get_account().get_provider_type() == 'google' and o.get_calendar() for o in accounts)
    return sorted(events)[:4], google, errors


def agenda_entry(component, start, end, now, zone):
    def local(t):
        if t.is_date():
            return datetime(t.get_year(), t.get_month(), t.get_day())
        return datetime.fromtimestamp(t.as_timet_with_zone(t.get_timezone() or zone))

    if component.get_status() == ICalGLib.PropertyStatus.CANCELLED:
        return None
    begin, finish = local(start), local(end)
    tomorrow = now.date() + timedelta(days=1)
    if finish <= now or begin.date() > tomorrow:
        return None
    day = 'Tomorrow' if begin.date() == tomorrow else 'Today'
    if start.is_date():
        when = f'{day} · All day'
    elif begin <= now:
        when = f'Now · until {finish:%H:%M}' if finish.date() == now.date() else 'In progress'
    else:
        when = f'{day} · {begin:%H:%M}'
    return begin, when, component.get_summary() or 'Busy'


if __name__ == '__main__':
    import json
    from gi.repository import Gio
    entries, connected, failed = upcoming(Gio.Cancellable())
    print(json.dumps({'events': [(when, summary, start.date().isoformat())
                                for start, when, summary in entries],
                      'google': connected, 'errors': failed}))
