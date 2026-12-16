"""An X11 file-manager-style GTK drag source used only by the native E2E."""

import sys
from pathlib import Path

import gi

gi.require_version("Gtk", "3.0")
gi.require_version("Gdk", "3.0")
from gi.repository import Gdk, Gtk


def main(path):
    uri = path.resolve(strict=True).as_uri()
    source = Gtk.Button(label="試験ファイル")
    source.drag_source_set(
        Gdk.ModifierType.BUTTON1_MASK,
        [Gtk.TargetEntry.new("text/uri-list", 0, 0)],
        Gdk.DragAction.COPY,
    )

    def supply(widget, context, selection, info, stamp):
        selection.set_uris([uri])
        print("uri-sent", flush=True)

    source.connect("drag-data-get", supply)
    source.connect("drag-end", lambda *_: Gtk.main_quit())
    window = Gtk.Window(title="JK file drop fixture")
    window.set_default_size(185, 80)
    window.add(source)
    window.show_all()
    Gtk.main()


if __name__ == "__main__":
    main(Path(sys.argv[1]))
