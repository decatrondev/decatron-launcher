package net.decatron.look.mixin;

import java.io.IOException;
import java.io.InputStream;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CompletionException;
import net.minecraft.client.sounds.*;
import net.minecraft.resources.Identifier;
import net.decatron.look.*;
import org.spongepowered.asm.mixin.*;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.*;

@Mixin(SoundBufferLibrary.class)
abstract class SoundBufferLibraryMixin {
    /** La canción no está entre los recursos del juego sino en la carpeta del aspecto; se lee de a poco. */
    @Inject(method = "getStream", at = @At("HEAD"), cancellable = true)
    private void decatronLook$open(Identifier id, boolean looping, CallbackInfoReturnable<CompletableFuture<AudioStream>> cir) {
        if (!id.getNamespace().equals(Music.SPACE)) return;
        cir.setReturnValue(CompletableFuture.supplyAsync(() -> {
            try {
                InputStream in = Music.open();
                try { return new LoopingAudioStream(JOrbisAudioStream::new, in); } catch (IOException | RuntimeException e) { in.close(); throw e; }
            } catch (IOException e) { throw new CompletionException(e); }
        }));
    }
}
