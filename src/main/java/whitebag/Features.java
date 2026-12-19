package whitebag;

/** Parts of the pup that are switched off for now but kept, so they can come back by changing one line. */
final class Features {
    private Features() {
    }

    /**
     * Realm data from outside the game: RealmStock's event and key-pop feed (the Events tab) and atti.network's realm
     * list (the Realms tab, realm boss and wormhole pings, and the server names it helps learn). Off since 2.34.50:
     * the tabs aren't shown and nothing is fetched. Set to true to bring it all back.
     */
    static final boolean REALM_FEEDS = false;
}
