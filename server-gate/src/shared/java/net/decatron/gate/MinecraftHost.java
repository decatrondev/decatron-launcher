package net.decatron.gate;

import java.util.List;
import net.minecraft.network.chat.Component;
import net.minecraft.server.dedicated.DedicatedServer;
import net.minecraft.server.level.ServerPlayer;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

/** El servidor de Minecraft con mods, visto por la puerta. Lo propio de Fabric, NeoForge o Forge está en Platform. */
public final class MinecraftHost implements Gate.Host {
    private static final Logger LOG = LoggerFactory.getLogger("decatron-gate");
    private final DedicatedServer server;

    private MinecraftHost(DedicatedServer server) { this.server = server; }

    public static void started(DedicatedServer server) {
        Gate.start(Platform.config(), new MinecraftHost(server), server.usesAuthentication(), server.getPlayerList().isUsingWhitelist());
    }

    @Override public String minecraft() { return server.getServerVersion(); }
    @Override public String loader() { return Platform.LOADER; }
    @Override public String folder() { return "config"; }
    @Override public int online() { return server.getPlayerList().getPlayerCount(); }
    @Override public void info(String text) { LOG.info(text); }
    @Override public void warn(String text) { LOG.warn(text); }

    @Override public void recheck() {
        server.execute(() -> {
            for (ServerPlayer p : List.copyOf(server.getPlayerList().getPlayers())) {
                String why = Gate.denied(p.getUUID(), p.getScoreboardName(), Admins.is(server.getPlayerList(), p));
                if (why == null) continue;
                LOG.info("Sale {}: ya no esta en la serie / removed from the series", p.getScoreboardName());
                p.connection.disconnect(Component.literal(why));
            }
        });
    }
}
