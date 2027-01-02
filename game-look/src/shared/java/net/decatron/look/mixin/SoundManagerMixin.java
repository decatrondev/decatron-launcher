package net.decatron.look.mixin;

import net.decatron.look.*;
import org.spongepowered.asm.mixin.*;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.*;

@Mixin(net.minecraft.client.sounds.SoundManager.class)
abstract class SoundManagerMixin {
    @Inject(method = "stop()V", at = @At("HEAD"), cancellable = true)
    private void decatronLook$keep(CallbackInfo ci) { if (Music.keep()) ci.cancel(); }
}
