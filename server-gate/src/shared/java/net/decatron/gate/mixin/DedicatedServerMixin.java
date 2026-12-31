package net.decatron.gate.mixin;

import net.decatron.gate.MinecraftHost;
import net.minecraft.server.dedicated.DedicatedServer;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

@Mixin(DedicatedServer.class)
abstract class DedicatedServerMixin {
    @Inject(method = "initServer", at = @At("RETURN"))
    private void decatronGate$started(CallbackInfoReturnable<Boolean> cir) {
        if (cir.getReturnValue()) MinecraftHost.started((DedicatedServer) (Object) this);
    }
}
