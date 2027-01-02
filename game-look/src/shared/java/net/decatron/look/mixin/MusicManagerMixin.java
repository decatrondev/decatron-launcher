package net.decatron.look.mixin;

import net.decatron.look.*;
import org.spongepowered.asm.mixin.*;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.*;

@Mixin(net.minecraft.client.sounds.MusicManager.class)
abstract class MusicManagerMixin {
    @Inject(method = "tick", at = @At("HEAD"), cancellable = true)
    private void decatronLook$wait(CallbackInfo ci) { if (Music.instead()) ci.cancel(); }
}
