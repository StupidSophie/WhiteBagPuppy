package whitebag;

/**
 * The name the pup shows itself as: "White Bag Puppy", or "White Bag Ouppy" (Settings > Look and sounds > "Call me White Bag
 * Ouppy", saved as "app.name").
 * Used for the window and taskbar, the tray icon, Windows notifications, the pup's own pages and the posts it sends to
 * Discord. Not changed: file names (settings, history, the Windows start-up shortcut), the version tag Biscuit reads
 * (WhiteBagPuppy/x.y.z) and the exe's own install shortcut.
 */
final class AppName {
    static final String DEFAULT = "White Bag Puppy";
    static final String OUPPY = "White Bag Ouppy";
    static final int MAX = 24;
    private static volatile String name = DEFAULT;
    /** Told when the name changes (the window title and tray follow it). */
    static volatile Runnable onChange = () -> { };

    private AppName() {
    }

    static String get() {
        return name;
    }

    /** Uses this name (blank, or only spaces and odd characters, means the usual "White Bag Puppy"). */
    static void set(String wanted) {
        String n = clean(wanted);
        if (!n.equals(name)) {
            name = n;
            try {
                onChange.run();
            } catch (Throwable ignored) {
            }
        }
    }

    /** One line, no control characters or quotes, at most {@link #MAX} characters; blank means the usual name. */
    static String clean(String s) {
        if (s == null) return DEFAULT;
        StringBuilder b = new StringBuilder();
        for (char c : s.toCharArray()) {
            if (Character.isISOControl(c) || c == '"' || c == '\\') continue;
            b.append(c);
        }
        String t = b.toString().replaceAll("\\s+", " ").trim();
        if (t.length() > MAX) t = t.substring(0, MAX).trim();
        return t.isEmpty() ? DEFAULT : t;
    }

    static boolean isCustom() {
        return !DEFAULT.equals(name);
    }
}
