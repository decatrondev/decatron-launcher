package net.decatron.gate;

import net.minecraft.server.level.ServerPlayer;
import net.minecraft.server.players.PlayerList;

/** Los administradores del servidor (ops) entran siempre. */
final class Admins {
    static boolean is(PlayerList players, ServerPlayer p) { return players.isOp(p.getGameProfile()); }
    private Admins() {}
}
