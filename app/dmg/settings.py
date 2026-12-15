# dmgbuild settings for Habibi's .dmg: the app on the left, an Applications link on the
# right, and dmgbuild's built-in arrow between them. Run by app/scripts/make-dmg.sh, which
# passes the app's path as -D app=... and the volume icon as -D icon=...
import os.path

app = defines["app"]  # noqa: F821 (dmgbuild provides `defines`)
app_name = os.path.basename(app)

format = "ULMO"  # LZMA; needs macOS 10.15+, and Habibi needs 14.2+
filesystem = "HFS+"
files = [app]
symlinks = {"Applications": "/Applications"}
icon = defines["icon"]  # noqa: F821
# No hide_extensions: it sets com.apple.FinderInfo on the bundle, which breaks
# `codesign --verify --strict` (Finder hides ".app" anyway).

background = "builtin-arrow"
window_rect = ((200, 120), (640, 280))
default_view = "icon-view"
show_status_bar = False
show_toolbar = False
show_pathbar = False
show_sidebar = False
icon_size = 128
text_size = 14
icon_locations = {
    app_name: (140, 120),
    "Applications": (500, 120),
}
