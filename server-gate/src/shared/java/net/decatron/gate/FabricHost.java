package net.decatron.gate;

import java.util.List;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.network.chat.Component;
import net.minecraft.server.dedicated.DedicatedServer;
import net.minecraft.server.level.ServerPlayer;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

/** El servidor de Minecraft con Fabric, visto por la puerta. */
public final class FabricHost implements Gate.Host {
    private static final Logger LOG = LoggerFactory.getLogger("decatron-gate");
    private final DedicatedServer server;

    private FabricHost(DedicatedServer server) { this.server = server; }

    public static void started(DedicatedServer server) {
        if (!server.usesAuthentication()) LOG.warn("online-mode=false: la puerta no puede saber quien es cada jugador y no deja entrar a nadie. / online-mode=false: nobody can join.");
        if (server.getPlayerList().isUsingWhitelist()) LOG.warn("La lista blanca de Minecraft esta encendida y tambien rechaza a los aceptados: pon white-list=false en server.properties. / Minecraft's whitelist is on and also rejects accepted players: set white-list=false in server.properties.");
        Gate.start(FabricLoader.getInstance().getConfigDir(), new FabricHost(server));
    }

    @Override public String minecraft() { return FabricLoader.getInstance().getModContainer("minecraft").map(m -> m.getMetadata().getVersion().getFriendlyString()).orElse(""); }
    @Override public String loader() { return "fabric"; }
    @Override public int online() { return server.getPlayerList().getPlayerCount(); }
    @Override public void info(String text) { LOG.info(text); }
    @Override public void warn(String text) { LOG.warn(text); }

    @Override public void recheck() {
        server.execute(() -> {
            for (ServerPlayer p : List.copyOf(server.getPlayerList().getPlayers())) {
                String why = Gate.denied(p.getUUID(), Admins.is(server.getPlayerList(), p));
                if (why == null) continue;
                LOG.info("Sale {}: ya no esta en la serie / removed from the series", p.getScoreboardName());
                p.connection.disconnect(Component.literal(why));
            }
        });
    }
}
