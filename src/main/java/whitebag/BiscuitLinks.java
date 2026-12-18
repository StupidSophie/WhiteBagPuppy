package whitebag;

/**
 * Biscuit links (2.34.29, moved out of WhiteBagNotifier): where UPE posts go, the UPE gear added to them, finding the
 * /pup link among the saved settings, and Biscuit's moves between addresses.
 */
final class BiscuitLinks {
    private BiscuitLinks() {
    }

    /**
     * Where UPE posts go: the contest webhook if one is saved, else (2.31 and newer) the Biscuit link with kind=upe, which
     * Biscuit posts in the link owner's own UPE channel; "" if neither.
     */
    static String upeUrl(java.util.Properties s) {
        String c = s.getProperty("contest.webhook", "").trim();
        if (DiscordWebhook.isBiscuitLink(c)) return DiscordWebhook.forKind(c, "upe"); // a /pup link pasted here works too
        String biscuit = biscuitLinkIn(s);
        // the /pup link wins over a plain webhook (2.32.4), unless someone asked for their webhooks
        if (biscuit != null && !"true".equals(s.getProperty("biscuit.preferWebhooks"))) return DiscordWebhook.forKind(biscuit, "upe");
        if (DiscordWebhook.isDiscordWebhook(c)) return c;
        return biscuit == null ? "" : DiscordWebhook.forKind(biscuit, "upe");
    }

    /** The /pup link saved in any box (bags, deaths, badges, UPE), or null. */
    /**
     * 2.34.25: a UPE post through a Biscuit link also says what the UPE character is wearing, so the /upe leaderboard
     * shows their gear even when "Tell my guild's Biscuit when I'm online" is off. Plain webhooks get nothing extra.
     */
    static String withGear(String url, Account a) {
        if (a == null || !DiscordWebhook.isBiscuitLink(url)) return url;
        int[] gear = a.me.equipped();
        String name = a.me.myName();
        if (gear == null || gear.length != 4 || name.isEmpty()) return url;
        StringBuilder b = new StringBuilder(url).append("&gname=").append(urlEncode(name)).append("&gear=");
        for (int k = 0; k < 4; k++) b.append(k > 0 ? "," : "").append(gear[k]);
        int[] rar = a.me.equippedRarity();
        if (rar != null && rar.length == 4) {
            b.append("&grar=");
            for (int k = 0; k < 4; k++) b.append(k > 0 ? "," : "").append(rar[k]);
        }
        int charId = a.me.charId();
        if (charId > 0) b.append("&gchar=").append(charId);
        int cls = a.me.myClassType();
        if (cls > 0) b.append("&gcls=").append(urlEncode(AboutMe.objectName(cls, "")));
        return b.toString();
    }

    /** What a character died wearing, for a death post sent to a Biscuit link (2.34.30): the /upe leaderboard
     *  shows it for runs that are over. Empty for webhooks or when there's nothing to say. */
    static String deathGear(String url, String name, int charId, int classType, int[] gear) {
        if (!DiscordWebhook.isBiscuitLink(url) || name == null || name.isEmpty() || gear == null || gear.length != 4) return "";
        StringBuilder b = new StringBuilder("&gname=").append(urlEncode(name)).append("&gear=");
        for (int k = 0; k < 4; k++) b.append(k > 0 ? "," : "").append(gear[k]);
        if (charId > 0) b.append("&gchar=").append(charId);
        if (classType > 0) b.append("&gcls=").append(urlEncode(AboutMe.objectName(classType, "")));
        return b.toString();
    }

    /**
     * A pasted link must update both settings and the field before saveSettings reads that field.
     * The callback keeps the UI update in this operation so the order cannot accidentally be reversed.
     */
    static void preparePastedLink(java.util.Properties settings, String url, java.util.function.Consumer<String> updateField) {
        settings.setProperty("webhook.url", url);
        if (updateField != null) updateField.accept(url);
    }

    static String biscuitLinkIn(java.util.Properties s) {
        for (String k : new String[]{"webhook.url", "deaths.url", "badges.url", "contest.webhook"}) {
            String u = s.getProperty(k, "");
            if (DiscordWebhook.isBiscuitLink(u)) return u.trim();
        }
        return null;
    }

    /** Biscuit's old addresses and where it lives now. Its links keep their code, so only the address changes. */
    private static final String[][] BISCUIT_MOVED = {
            {"femcore-production.up.railway.app", "femcore.gay"},
    };

    /** A link at Biscuit's current address (anything else comes back unchanged). Also used for posts held in the outbox. */
    static String movedBiscuit(String value) {
        if (value == null) return null;
        String updated = DiscordWebhook.withScheme(value);
        for (String[] m : BISCUIT_MOVED) {
            updated = updated.replaceAll("(?i)(https?://)" + java.util.regex.Pattern.quote(m[0]) + "(?=[/?#]|$)", "https://" + m[1]);
        }
        return updated;
    }

    private static String urlEncode(String s) {
        try {
            return java.net.URLEncoder.encode(s, "UTF-8");
        } catch (Exception e) {
            return s;
        }
    }
}
