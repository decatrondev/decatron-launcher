package net.decatron.gate.mixin;

import net.minecraft.server.players.NameAndId;
import java.net.SocketAddress;
import net.decatron.gate.Gate;
import net.minecraft.network.chat.Component;
import net.minecraft.server.players.PlayerList;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

/** El mismo punto donde Minecraft mira los baneos y su lista blanca. Solo cierra más: lo que Minecraft ya rechazó sigue rechazado. */
@Mixin(PlayerList.class)
abstract class PlayerListMixin {
    @Inject(method = "canPlayerLogin", at = @At("RETURN"), cancellable = true)
    private void decatronGate$check(SocketAddress address, NameAndId who, CallbackInfoReturnable<Component> cir) {
        if (cir.getReturnValue() != null) return;
        String why = Gate.entry(who.id(), who.name(), ((PlayerList) (Object) this).isOp(who));
        if (why != null) cir.setReturnValue(Component.literal(why));
    }
}
