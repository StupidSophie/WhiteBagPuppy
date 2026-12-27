package whitebag;

/**
 * 2.34.57: whether Biscuit still takes your link. Each new /pup link turns the old one off, so a pup can be left
 * holding a dead one; before, that only showed as a line in the log. Biscuit's answers set it (a refused link: 401 or
 * 403; anything getting through clears it) and Home shows a warning while it's dead.
 */
final class LinkHealth {
    private LinkHealth() {
    }

    private static volatile boolean dead;
    /** Called (on any thread) when it changes. */
    static volatile Runnable onChange;

    static boolean dead() {
        return dead;
    }

    /** One of Biscuit's answers to your link: 2xx it works, 401/403 it's been turned off; anything else says nothing. */
    static void answered(String url, int code) {
        if (url == null || !(DiscordWebhook.isBiscuitLink(url) || DiscordWebhook.isBiscuitLink(url.trim().replaceFirst("(&kind=\\w+)&.*$", "$1"))))
            return;
        if (code >= 200 && code < 300) set(false);
        else if (code == 401 || code == 403) set(true);
    }

    /** A new link was pasted: give it the benefit of the doubt until Biscuit answers. */
    static void newLink() {
        set(false);
    }

    private static void set(boolean now) {
        if (dead == now) return;
        dead = now;
        Runnable r = onChange;
        if (r != null) r.run();
    }
}
