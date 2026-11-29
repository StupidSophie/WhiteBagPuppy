package whitebag;

import packets.Packet;
import packets.PacketType;
import packets.incoming.ChestRewardResultPacket;
import packets.incoming.ClaimRewardsInfoPromptPacket;

import java.util.ArrayList;
import java.util.List;
import java.util.function.Consumer;

/**
 * Rewards you claim from the season's Missions, for the UPE contest: when you claim one (CLAIM_MISSION), the items
 * the game sends back in the next few seconds are scored like a bag. The first few claims are also noted in
 * missions-debug.txt (only the names of the messages that follow and reward item numbers; never chat), in case the
 * game sends the reward some other way.
 */
final class MissionRewards {
    private static final long WINDOW_MS = 20_000;
    private static int debugClaimsLeft = 5;

    private final Consumer<int[]> onReward;
    private final Consumer<String> log;
    private volatile long claimAt;
    private volatile boolean gotOne;

    MissionRewards(Consumer<int[]> onReward, Consumer<String> log) {
        this.onReward = onReward;
        this.log = log;
    }

    void register(Bus bus) {
        bus.register(PacketType.CLAIM_MISSION, p -> {
            packets.outgoing.ClaimMissionPacket c = (packets.outgoing.ClaimMissionPacket) p;
            claimAt = System.currentTimeMillis();
            gotOne = false;
            boolean debugging;
            synchronized (MissionRewards.class) {
                debugging = debugClaimsLeft-- > 0;
            }
            if (debugging) {
                debug("claimed mission " + c.missionPositionalIdx + " (season " + c.seasonId + ")");
                bus.spy = q -> {
                    if (System.currentTimeMillis() - claimAt > WINDOW_MS) {
                        bus.spy = null;
                        return;
                    }
                    debug("  then " + q.getClass().getSimpleName() + rewardText(q));
                };
            }
            // nothing came back that the pup could read: say so, so it doesn't look like it was missed silently
            Thread t = new Thread(() -> {
                try {
                    Thread.sleep(WINDOW_MS);
                } catch (InterruptedException ignored) {
                }
                if (!gotOne && log != null) log.accept("*sniffs* you claimed a mission reward, but the game didn't show me what it was "
                        + "(it may have gone to your gift chest), so it isn't on the UPE log.");
            }, "mission-reward");
            t.setDaemon(true);
            t.start();
        });
        bus.register(PacketType.CLAIM_REWARDS_INFO_PROMPT, p -> take(((ClaimRewardsInfoPromptPacket) p).contents));
        bus.register(PacketType.CHEST_REWARD_RESULT, p -> take(((ChestRewardResultPacket) p).contents));
    }

    /** The items of the claim just made (once per claim). */
    private void take(int[] contents) {
        if (contents == null || gotOne || System.currentTimeMillis() - claimAt > WINDOW_MS) return;
        List<Integer> ids = new ArrayList<>();
        for (int id : contents) if (id > 0) ids.add(id);
        if (ids.isEmpty()) return;
        gotOne = true;
        int[] out = new int[ids.size()];
        for (int i = 0; i < out.length; i++) out[i] = ids.get(i);
        onReward.accept(out);
    }

    private static String rewardText(Packet q) {
        int[] c = q instanceof ClaimRewardsInfoPromptPacket ? ((ClaimRewardsInfoPromptPacket) q).contents
                : q instanceof ChestRewardResultPacket ? ((ChestRewardResultPacket) q).contents : null;
        return c == null ? "" : " " + java.util.Arrays.toString(c);
    }

    private static synchronized void debug(String line) {
        try (java.io.FileWriter w = new java.io.FileWriter("missions-debug.txt", true)) {
            w.write(new java.text.SimpleDateFormat("d MMM HH:mm:ss").format(new java.util.Date()) + "  " + line + "\r\n");
        } catch (Exception ignored) {
        }
    }
}
